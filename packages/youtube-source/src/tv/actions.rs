//! Signed TV playlist and subscription controls. Read once to bind the target to the
//! current video. Writes block for a second request to verify state on the same account.
//! spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls

use super::{AccessToken, SourceError, VideoId, innertube, membership, playlist_edit, text};
use crate::YouTubeClient;
use serde_json::{Value, json};
use std::collections::BTreeSet;

mod history;
mod uploads;
pub use uploads::ChannelPage;

/// The account's playlist identifier.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PlaylistId(String);

/// The video owner's canonical channel identifier.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ChannelId(String);

/// One playlist offered for a specific video, in provider order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaylistOption {
    /// The only target this option may edit.
    id: PlaylistId,
    /// Video for which membership was checked.
    video: VideoId,
    /// Account's playlist name.
    pub title: String,
    /// Confirmed membership.
    pub saved: bool,
}

impl PlaylistOption {
    /// Stable playlist identifier, independent of title or position.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id.0
    }

    /// Video for which this option is valid.
    #[must_use]
    pub fn video(&self) -> &VideoId {
        &self.video
    }
}

/// Bounded display fields for a recording whose tile lacks a complete credit.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
#[derive(Debug)]
pub struct RecordingLabels {
    /// The matched primary owner.
    pub channel: String,
    /// Relative date, in the provider's locale.
    pub published: Option<String>,
    /// Lifetime views for playback only.
    pub views: Option<String>,
}

/// Primary video owner with confirmed account state and optional video labels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoChannel {
    /// Subscription target.
    id: ChannelId,
    /// Video identifying the owner on readback.
    video: VideoId,
    /// Channel display name.
    pub name: String,
    /// Verified primary owner image, independent of channel branding availability.
    avatar: Option<String>,
    /// Confirmed subscription state.
    pub subscribed: bool,
    /// Publication label in the provider's locale.
    pub published: Option<String>,
    /// View count label in the provider's locale.
    pub views: Option<String>,
}

impl VideoChannel {
    /// Stable channel identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id.0
    }

    /// Video whose owner was identified.
    #[must_use]
    pub fn video(&self) -> &VideoId {
        &self.video
    }
}

// spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
impl YouTubeClient {
    /// Read the account's playlist picker for this video.
    ///
    /// # Errors
    /// Fails on request errors or malformed or ambiguous playlist data.
    pub fn playlists(
        &self,
        token: &AccessToken,
        video: &VideoId,
    ) -> Result<Vec<PlaylistOption>, SourceError> {
        signed(token).playlists(video)
    }

    /// Change one selected playlist and return the refreshed picker.
    ///
    /// # Errors
    /// Fails on request errors or when the new membership cannot be confirmed.
    pub fn set_playlist(
        &self,
        token: &AccessToken,
        option: &PlaylistOption,
        saved: bool,
    ) -> Result<Vec<PlaylistOption>, SourceError> {
        signed(token).set_playlist(option, saved)
    }

    /// Return the current broadcast's channel name and audience label.
    ///
    /// # Errors
    /// Fails on request errors, mismatched videos or missing live metadata.
    pub fn live_audience(
        &self,
        token: &AccessToken,
        video: &VideoId,
    ) -> Result<(String, String), SourceError> {
        signed(token).live_audience(video)
    }

    /// Read labels without opening the player or changing account state.
    ///
    /// # Errors
    /// Reject mismatched videos, broadcasts and responses without a primary owner.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    pub fn recording_labels(
        &self,
        token: &AccessToken,
        video: &VideoId,
    ) -> Result<RecordingLabels, SourceError> {
        let response = signed(token).request("next", json!({"videoId":video.as_str()}))?;
        recording_labels(&response, video)
    }

    /// Identify the active video's channel and read its subscription state.
    ///
    /// # Errors
    /// Fails on request errors or missing or ambiguous owner or subscription data.
    pub fn video_channel(
        &self,
        token: &AccessToken,
        video: &VideoId,
    ) -> Result<VideoChannel, SourceError> {
        signed(token).channel(video)
    }

    /// Change the subscription and return the confirmed channel.
    ///
    /// # Errors
    /// Fails on request errors or when the same video and owner do not confirm the change.
    pub fn set_subscription(
        &self,
        token: &AccessToken,
        channel: &VideoChannel,
        subscribed: bool,
    ) -> Result<VideoChannel, SourceError> {
        signed(token).set_subscription(channel, subscribed)
    }
}

/// Account operations share one transport for the edit and its readback.
struct Actions<F>(F);

/// Bind the worker's access token for this operation.
fn signed(token: &AccessToken) -> Actions<impl Fn(&str, Value) -> Result<Value, SourceError>> {
    Actions(|path: &str, body| innertube(token, path, body))
}

// spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
impl<F: FnMut(&str, Value) -> Result<Value, SourceError>> Actions<F> {
    /// Reject application-level failures even under HTTP success.
    fn request(&mut self, path: &str, body: Value) -> Result<Value, SourceError> {
        let result = (self.0)(path, body)?;
        if !result.is_object()
            || result.get("error").is_some()
            || result
                .get("status")
                .is_some_and(|status| status != "STATUS_SUCCEEDED")
            || result
                .get("alerts")
                .and_then(Value::as_array)
                .is_some_and(|alerts| {
                    alerts.iter().any(|alert| {
                        alert
                            .pointer("/alertRenderer/type")
                            .is_some_and(|kind| kind == "ERROR")
                    })
                })
        {
            return Err(SourceError::InvalidResponse);
        }
        Ok(result)
    }

    /// Read only direct picker options. A duplicate ID would give conflicting edit targets.
    fn playlists(&mut self, video: &VideoId) -> Result<Vec<PlaylistOption>, SourceError> {
        let response = self.request(
            "playlist/get_add_to_playlist",
            json!({"videoIds": [video.as_str()]}),
        )?;
        let picker = unique(
            array(&response, "/contents")?
                .iter()
                .filter_map(|item| item.get("addToPlaylistRenderer")),
        )?;
        let mut seen = BTreeSet::new();
        array(picker, "/playlists")?
            .iter()
            .filter_map(|item| item.get("playlistAddToOptionRenderer"))
            .map(|option| {
                let id = identifier(option.get("playlistId"))?;
                if !seen.insert(id) {
                    return Err(SourceError::InvalidResponse);
                }
                for (key, saved) in [
                    ("addToPlaylistServiceEndpoint", true),
                    ("removeFromPlaylistServiceEndpoint", false),
                ] {
                    if let Some(endpoint) = option.get(key) {
                        validate_edit(endpoint, id, video, saved)?;
                    }
                }
                Ok(PlaylistOption {
                    id: PlaylistId(id.to_owned()),
                    video: video.clone(),
                    title: text(option.get("title")).ok_or(SourceError::InvalidResponse)?,
                    saved: membership(option)?,
                })
            })
            .collect()
    }

    /// Reordering or renaming a playlist cannot cause a different option to confirm the edit.
    fn set_playlist(
        &mut self,
        option: &PlaylistOption,
        saved: bool,
    ) -> Result<Vec<PlaylistOption>, SourceError> {
        if saved != option.saved {
            drop(self.request(
                "browse/edit_playlist",
                playlist_edit(option.id(), option.video(), saved),
            )?);
        }
        let updated = self.playlists(option.video())?;
        let confirmed = updated
            .iter()
            .find(|entry| entry.id == option.id)
            .ok_or(SourceError::InvalidResponse)?;
        if confirmed.saved != saved {
            return Err(if saved == option.saved {
                SourceError::InvalidResponse
            } else {
                SourceError::MembershipPending
            });
        }
        Ok(updated)
    }

    /// An ended broadcast can return a recording's lifetime views at the same address.
    fn live_audience(&mut self, video: &VideoId) -> Result<(String, String), SourceError> {
        let response = self.request("next", json!({"videoId":video.as_str()}))?;
        let (metadata, owner) = primary_owner(&response, video)?;
        let count = metadata
            .pointer("/viewCount/videoViewCountRenderer")
            .filter(|renderer| renderer.get("isLive").and_then(Value::as_bool) == Some(true))
            .and_then(|renderer| renderer.get("viewCount"))
            .and_then(super::audience_label)
            .ok_or(SourceError::InvalidResponse)?;
        let channel = text(owner.get("title")).ok_or(SourceError::InvalidResponse)?;
        Ok((channel, count))
    }

    /// Read primary watch results only. Autoplay, pivots and engagement panels have their own owners.
    fn channel(&mut self, video: &VideoId) -> Result<VideoChannel, SourceError> {
        let response = self.request("next", json!({"videoId":video.as_str()}))?;
        let (metadata, owner) = primary_owner(&response, video)?;
        let (id, subscribed) = subscription(owner)?;
        Ok(VideoChannel {
            id,
            video: video.clone(),
            name: text(owner.get("title")).ok_or(SourceError::InvalidResponse)?,
            avatar: owner
                .pointer("/thumbnail/thumbnails")
                .and_then(Value::as_array)
                .and_then(|images| {
                    images
                        .iter()
                        .rev()
                        .filter_map(|entry| entry.get("url")?.as_str())
                        .map(super::absolute_url)
                        .find(|url| crate::approved_branding(url))
                }),
            subscribed,
            published: ["publishedTimeText", "publishedTime", "dateText"]
                .iter()
                .find_map(|key| text(metadata.get(key))),
            views: text(metadata.pointer("/viewCount/videoViewCountRenderer/viewCount"))
                .or_else(|| text(metadata.get("viewCountText"))),
        })
    }

    /// Leave notification settings unchanged and require confirmation from the original owner.
    fn set_subscription(
        &mut self,
        channel: &VideoChannel,
        subscribed: bool,
    ) -> Result<VideoChannel, SourceError> {
        if subscribed != channel.subscribed {
            let path = if subscribed {
                "subscription/subscribe"
            } else {
                "subscription/unsubscribe"
            };
            drop(self.request(path, json!({"channelIds":[channel.id()], "params":""}))?);
        }
        let updated = self.channel(channel.video())?;
        if updated.id != channel.id || updated.subscribed != subscribed {
            return Err(SourceError::InvalidResponse);
        }
        Ok(updated)
    }
}

/// Resolve only the selected video’s primary metadata and channel, excluding suggestions.
fn primary_owner<'a>(
    response: &'a Value,
    video: &VideoId,
) -> Result<(&'a Value, &'a Value), SourceError> {
    if response
        .pointer("/currentVideoEndpoint/watchEndpoint/videoId")
        .and_then(Value::as_str)
        != Some(video.as_str())
    {
        return Err(SourceError::InvalidResponse);
    }
    let items = array(
        response,
        "/contents/singleColumnWatchNextResults/results/results/contents",
    )?
    .iter()
    .filter_map(|item| item.pointer("/itemSectionRenderer/contents")?.as_array())
    .flatten();
    let metadata = unique(
        items
            .clone()
            .filter_map(|item| item.get("videoMetadataRenderer")),
    )?;
    if metadata
        .get("videoId")
        .is_some_and(|id| id != video.as_str())
    {
        return Err(SourceError::InvalidResponse);
    }
    let owner = unique(
        metadata
            .pointer("/owner/videoOwnerRenderer")
            .into_iter()
            .chain(items.filter_map(|item| item.get("videoOwnerRenderer"))),
    )?;
    Ok((metadata, owner))
}

/// Only dateText is relative. publishedTimeText can be an absolute calendar date.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn recording_labels(response: &Value, video: &VideoId) -> Result<RecordingLabels, SourceError> {
    let (metadata, owner) = primary_owner(response, video)?;
    let count = metadata.pointer("/viewCount/videoViewCountRenderer");
    if count.is_some_and(|value| value.get("isLive").is_some_and(|live| live != false)) {
        return Err(SourceError::InvalidResponse);
    }
    let channel = owner
        .get("title")
        .and_then(super::tile_label)
        .ok_or(SourceError::InvalidResponse)?;
    Ok(RecordingLabels {
        channel,
        published: metadata.get("dateText").and_then(super::tile_label),
        views: count
            .and_then(|value| value.get("viewCount"))
            .and_then(super::audience_label),
    })
}

/// Chat discovery is read-only and may have no subscription control.
pub(super) fn chat_owner(response: &Value, video: &VideoId) -> Option<String> {
    let (_, owner) = primary_owner(response, video).ok()?;
    let browse = owner.pointer("/navigationEndpoint/browseEndpoint/browseId");
    let button = owner.pointer("/subscribeButton/subscribeButtonRenderer/channelId");
    let channel = owner.get("channelId");
    let id = browse.or(button).or(channel)?.as_str()?;
    (id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        && [browse, button, channel]
            .into_iter()
            .flatten()
            .all(|value| value == id))
    .then(|| id.to_owned())
}

/// Require a list at a known location.
fn array<'a>(value: &'a Value, path: &str) -> Result<&'a [Value], SourceError> {
    value
        .pointer(path)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or(SourceError::InvalidResponse)
}

/// Require exactly one match before binding any mutation target.
fn unique<T>(mut values: impl Iterator<Item = T>) -> Result<T, SourceError> {
    values
        .next()
        .filter(|_| values.next().is_none())
        .ok_or(SourceError::InvalidResponse)
}

/// Provider identifiers are bare ASCII URL-safe values.
pub(super) fn identifier(value: Option<&Value>) -> Result<&str, SourceError> {
    value
        .and_then(Value::as_str)
        .filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .ok_or(SourceError::InvalidResponse)
}

/// The picker can carry suggested commands. Check their targets without retaining them.
fn validate_edit(
    endpoint: &Value,
    id: &str,
    video: &VideoId,
    saved: bool,
) -> Result<(), SourceError> {
    let edit = endpoint
        .get("playlistEditEndpoint")
        .ok_or(SourceError::InvalidResponse)?;
    let action = unique(array(edit, "/actions")?.iter())?;
    let expected = super::playlist_action(video, saved);
    if identifier(edit.get("playlistId"))? != id
        || ["action", "addedVideoId", "removedVideoId"]
            .iter()
            .any(|key| action.get(key) != expected.get(key))
    {
        return Err(SourceError::InvalidResponse);
    }
    Ok(())
}

/// Check the owner's browse target and button against each other and the advertised commands.
fn subscription(owner: &Value) -> Result<(ChannelId, bool), SourceError> {
    const CHANNEL_ID_LENGTH: usize = 24;
    let button = owner
        .pointer("/subscribeButton/subscribeButtonRenderer")
        .ok_or(SourceError::InvalidResponse)?;
    let id = identifier(button.get("channelId"))?;
    let subscribed = button
        .get("subscribed")
        .and_then(Value::as_bool)
        .ok_or(SourceError::InvalidResponse)?;
    if !id.starts_with("UC")
        || id.len() != CHANNEL_ID_LENGTH
        || owner
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .is_some_and(|browse| browse != id)
        || owner.get("channelId").is_some_and(|channel| channel != id)
        || owner
            .get("subscribed")
            .is_some_and(|state| state != subscribed)
        || button.get("enabled").is_some_and(|value| value != true)
    {
        return Err(SourceError::InvalidResponse);
    }
    let mut conflict = false;
    super::walk(button, 0, &mut |fields, _| {
        if let Some(targets) = fields.get("channelIds") {
            conflict |= targets
                .as_array()
                .is_none_or(|entries| !matches!(entries.as_slice(), [target] if target == id));
        }
        !conflict
    });
    if conflict {
        return Err(SourceError::InvalidResponse);
    }
    Ok((ChannelId(id.to_owned()), subscribed))
}

#[cfg(test)]
mod tests {
    //! Offline TV actions with synthetic primary and unrelated targets.
    use super::{Actions, SourceError, VideoId};
    use serde_json::{Value, json};

    /// Primary channel in the signed TV response.
    const CHANNEL: &str = "UCabcdefghijklmnopqrstuv";
    /// Another valid channel cannot confirm a write.
    const OTHER: &str = "UCabcdefghijklmnopqrstuw";

    /// A picker containing both Watch later and a user playlist.
    fn picker(state: &str) -> Value {
        json!({"contents":[{"addToPlaylistRenderer":{"playlists":[
            {"playlistAddToOptionRenderer":{"playlistId":"WL","title":{"simpleText":"Later"},"containsSelectedVideos":"ALL"}},
            {"playlistAddToOptionRenderer":{"playlistId":"PL_work","title":{"runs":[{"text":"Work"}]},"containsSelectedVideos":state,
              "addToPlaylistServiceEndpoint":{"playlistEditEndpoint":{"playlistId":"PL_work","actions":[{"addedVideoId":"video","action":"ACTION_ADD_VIDEO"}]}}}}
        ]}}]})
    }

    /// Watch-next metadata plus an unrelated suggestion.
    fn next(owner: &str, subscribed: bool) -> Value {
        json!({
            "currentVideoEndpoint":{"watchEndpoint":{"videoId":"video"}},
            "contents":{"singleColumnWatchNextResults":{"results":{"results":{"contents":[
                {"itemSectionRenderer":{"contents":[{"videoMetadataRenderer":{
                    "videoId":"video",
                    "owner":{"videoOwnerRenderer":{
                        "title":{"simpleText":"Author"},
                        "thumbnail":{"thumbnails":[{"url":"//yt3.ggpht.com/avatar"},{"url":"https://example.invalid/foreign"}]},
                        "navigationEndpoint":{"browseEndpoint":{"browseId":owner}},
                        "subscribeButton":{"subscribeButtonRenderer":{
                            "channelId":owner,"subscribed":subscribed,"enabled":true,
                            "serviceEndpoints":[{"subscribeEndpoint":{"channelIds":[owner],"params":"opaque"}}]
                        }}
                    }},
                    "publishedTimeText":{"simpleText":"Yesterday"},
                    "viewCount":{"videoViewCountRenderer":{"viewCount":{"simpleText":"90 views"}}}
                }}]}}
            ]}},"pivot":{"videoOwnerRenderer":{"subscribeButton":{"subscribeButtonRenderer":{"channelId":OTHER,"subscribed":true}}}}}}
        })
    }

    /// History lacks the relative date on some TV layouts.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    #[test]
    fn recording_labels_match_the_primary_recording_only() {
        let video = VideoId::try_from("video").expect("video");
        let mut response = next(CHANNEL, true);
        let other = VideoId::try_from("other").expect("other");
        assert!(super::recording_labels(&response, &other).is_err());
        let labels = super::recording_labels(&response, &video).expect("labels");
        assert_eq!(labels.channel, "Author");
        assert_eq!(labels.published, None);
        assert_eq!(labels.views.as_deref(), Some("90 views"));
        let path = "/contents/singleColumnWatchNextResults/results/results/contents/0/itemSectionRenderer/contents/0/videoMetadataRenderer";
        response.pointer_mut(path).expect("details")["dateText"] = json!({"simpleText":"6d ago"});
        let labels = super::recording_labels(&response, &video).expect("labels");
        assert_eq!(labels.published.as_deref(), Some("6d ago"));
        response.pointer_mut(path).expect("details")["viewCount"]["videoViewCountRenderer"]["isLive"] =
            json!(true);
        assert!(super::recording_labels(&response, &video).is_err());
    }

    /// Chat must never use the channel of a suggested video.
    #[test]
    fn chat_owner_requires_matching_primary_video() {
        let video = VideoId::try_from("video").expect("video");
        let response = next(CHANNEL, true);
        assert_eq!(
            super::chat_owner(&response, &video).as_deref(),
            Some(CHANNEL)
        );
        assert_eq!(super::chat_owner(&next("../bad", true), &video), None);
        assert_eq!(
            super::chat_owner(&response, &VideoId::try_from("other").expect("video")),
            None
        );
    }

    /// Direct TV upload with a watch target and optional display metadata.
    fn tile(id: &str) -> Value {
        json!({"tileRenderer":{
            "contentId":id,"contentType":"TILE_CONTENT_TYPE_VIDEO",
            "onSelectCommand":{"watchEndpoint":{"videoId":id}},
            "metadata":{"tileMetadataRenderer":{"title":{"simpleText":"Upload"}}},
            "header":{"tileHeaderRenderer":{
                "thumbnail":{"thumbnails":[{"url":format!("//i.ytimg.com/vi/{id}/default.jpg")}]},
                "thumbnailOverlays":[{"thumbnailOverlayTimeStatusRenderer":{
                    "style":"DEFAULT","text":{"simpleText":"3:12"}
                }}]
            }}
        }})
    }

    /// A signed Videos shelf or a decoy with a different endpoint.
    fn shelf(owner: &str, params: &str, items: &[Value]) -> Value {
        json!({"shelfRenderer":{
            "endpoint":{"browseEndpoint":{"browseId":owner,"params":params}},
            "content":{"horizontalListRenderer":{"items":items,"continuations":[{}]}}
        }})
    }

    /// Check the request sequence and reject any continuation or write.
    fn uploads(rows: &[Value]) -> Result<Vec<crate::Video>, SourceError> {
        let mut replies = [
            ("next", json!({"videoId":"video"}), next(CHANNEL, false)),
            (
                "browse",
                json!({"browseId":CHANNEL,"params":"EgZ2aWRlb3PyBgQKAjoA"}),
                json!({"contents":{"tvBrowseRenderer":{"content":{"tvSurfaceContentRenderer":{
                    "content":{"sectionListRenderer":{"contents":rows}}
                }}}}}),
            ),
        ]
        .into_iter();
        let result = Actions(|path: &str, body: Value| {
            replies
                .next()
                .filter(|(expected, request, _)| *expected == path && *request == body)
                .map(|(_, _, reply)| reply)
                .ok_or(SourceError::InvalidQuery)
        })
        .uploads(&VideoId::try_from("video")?);
        if replies.len() == 0 {
            result
        } else {
            Err(SourceError::InvalidQuery)
        }
    }

    /// INV-PRODUCT-001. Limit only after filtering, never borrow from another row.
    // spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
    #[test]
    fn inv_product_001_channel_videos_keep_only_matching_uploads() {
        let mut ad = tile("ad");
        ad["tileRenderer"]["isSponsored"] = json!(true);
        let mut conflict = tile("target");
        conflict["tileRenderer"]["contentId"] = json!("other");
        let mut foreign = tile("foreign");
        foreign["tileRenderer"]["channelId"] = json!(OTHER);
        let mut foreign_menu = tile("other_channel");
        foreign_menu["tileRenderer"]["onLongPressCommand"] = json!({
            "showMenuCommand":{"menu":{"menuRenderer":{"items":[
                {"menuNavigationItemRenderer":{"navigationEndpoint":{"browseEndpoint":{"browseId":OTHER}}}}
            ]}}}
        });
        let mut items = vec![
            ad,
            conflict,
            foreign,
            foreign_menu,
            tile("video"),
            tile("first"),
            tile("first"),
        ];
        items.extend((1..=15).map(|index| tile(&format!("upload{index}"))));
        let videos = valid(uploads(&[
            shelf(OTHER, "EgZ2aWRlb3MYAyAAcA", &[tile("wrong")]),
            shelf(CHANNEL, "featured", &[tile("suggested")]),
            shelf(CHANNEL, "EgZ2aWRlb3MYAyAAcA%3D", &items),
        ]));
        assert_eq!(videos.len(), 12);
        let first = &videos[0];
        assert_eq!(first.id.as_str(), "first");
        assert_eq!(first.channel.as_deref(), Some("Author"));
        assert_eq!(first.title, "Upload");
        assert_eq!(first.duration.as_deref(), Some("3:12"));
        assert_eq!(
            first.thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/first/default.jpg")
        );
        assert_eq!(videos[11].id.as_str(), "upload11");
    }

    /// No alternate feed on unavailable, ambiguous or unverified channel data.
    // spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
    #[test]
    fn channel_videos_fail_closed() {
        let playing = valid(VideoId::try_from("video"));
        let mut wrong = next(CHANNEL, true);
        wrong["currentVideoEndpoint"]["watchEndpoint"]["videoId"] = json!("other");
        assert_eq!(
            read("next", wrong).uploads(&playing),
            Err(SourceError::InvalidResponse)
        );
        let empty = shelf(CHANNEL, "EgZ2aWRlb3MYAyAAcA", &[]);
        assert_eq!(
            valid(uploads(&[
                empty.clone(),
                shelf(CHANNEL, "featured", &[tile("other")])
            ])),
            Vec::<crate::Video>::new()
        );
        assert_eq!(
            uploads(&[empty.clone(), empty]),
            Err(SourceError::InvalidResponse)
        );
        assert_eq!(
            Actions(|_: &str, _| Err(SourceError::Unauthorized)).uploads(&playing),
            Err(SourceError::Unauthorized)
        );
    }

    /// Surface fixture failures with the adapter error.
    fn valid<T>(result: Result<T, SourceError>) -> T {
        result.unwrap_or_else(|error| panic!("invalid TV fixture: {error}"))
    }

    /// A fake endpoint with one known read and no writes.
    fn read(
        path: &'static str,
        value: Value,
    ) -> Actions<impl FnMut(&str, Value) -> Result<Value, SourceError>> {
        Actions(move |actual: &str, _| {
            assert_eq!(actual, path);
            Ok(value.clone())
        })
    }

    /// Both edits must use the selected playlist and confirm the new state independently of WL.
    // spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
    #[test]
    fn edits_selected_playlist_and_requires_matching_readback() {
        let video = valid(VideoId::try_from("video"));
        let path = "playlist/get_add_to_playlist";
        for (before, after, saved, action) in [
            (
                "NONE",
                "ALL",
                true,
                json!({"action":"ACTION_ADD_VIDEO","addedVideoId":"video"}),
            ),
            (
                "ALL",
                "NONE",
                false,
                json!({"action":"ACTION_REMOVE_VIDEO_BY_VIDEO_ID","removedVideoId":"video"}),
            ),
        ] {
            let options = valid(read(path, picker(before)).playlists(&video));
            let [later, option] = options.as_slice() else {
                panic!("expected two playlists")
            };
            assert_eq!(later.id(), "WL");
            assert_eq!(option.title, "Work");
            assert_ne!(option.saved, saved);
            for state in [before, after] {
                let mut written = false;
                let mut actions = Actions(|endpoint: &str, body: Value| {
                    if written {
                        assert_eq!(endpoint, path);
                        assert_eq!(body, json!({"videoIds":["video"]}));
                        return Ok(picker(state));
                    }
                    assert_eq!(endpoint, "browse/edit_playlist");
                    assert_eq!(body, json!({"playlistId":"PL_work","actions":[action]}));
                    written = true;
                    Ok(json!({"status":"STATUS_SUCCEEDED"}))
                });
                let result = actions.set_playlist(option, saved);
                assert!(written);
                if state == after {
                    assert_eq!(valid(result).last().map(|entry| entry.saved), Some(saved));
                } else {
                    assert_eq!(result, Err(SourceError::MembershipPending));
                }
            }
        }
    }

    /// No partial membership, ambiguous identity, error or foreign target is actionable.
    // spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
    #[test]
    fn rejects_ambiguous_picker() {
        let video = valid(VideoId::try_from("video"));
        let mut duplicate = picker("NONE");
        duplicate["contents"][0]["addToPlaylistRenderer"]["playlists"][1]["playlistAddToOptionRenderer"]
            ["playlistId"] = json!("WL");
        let mut foreign = picker("ALL");
        foreign["contents"][0]["addToPlaylistRenderer"]["playlists"][1]["playlistAddToOptionRenderer"]
            ["addToPlaylistServiceEndpoint"]["playlistEditEndpoint"]["actions"][0]["addedVideoId"] =
            json!("other");
        let mut conflicting = picker("NONE");
        conflicting["contents"][0]["addToPlaylistRenderer"]["playlists"][1]["playlistAddToOptionRenderer"]
            ["addToPlaylistServiceEndpoint"]["playlistEditEndpoint"]["actions"][0]["removedVideoId"] =
            json!("other");
        for response in [
            picker("SOME"),
            picker(""),
            duplicate,
            foreign,
            conflicting,
            json!({"error":{}}),
            json!({}),
        ] {
            assert_eq!(
                read("playlist/get_add_to_playlist", response).playlists(&video),
                Err(SourceError::InvalidResponse)
            );
        }
    }

    /// A read-only live refresh needs no subscription button and cannot report lifetime views.
    #[test]
    fn audience_requires_current_live_metadata() {
        let video = valid(VideoId::try_from("video"));
        let mut response = next(CHANNEL, true);
        assert!(
            read("next", response.clone())
                .live_audience(&video)
                .is_err()
        );
        let metadata = &mut response["contents"]["singleColumnWatchNextResults"]["results"]["results"]
            ["contents"][0]["itemSectionRenderer"]["contents"][0]["videoMetadataRenderer"];
        metadata["owner"]["videoOwnerRenderer"]["subscribeButton"] = Value::Null;
        metadata["viewCount"]["videoViewCountRenderer"] = json!({
            "isLive":true, "viewCount":{"runs":[{"text":"1,152"},{"text":" watching now"}]}
        });
        assert_eq!(
            valid(read("next", response.clone()).live_audience(&video)),
            ("Author".to_owned(), "1,152 watching now".to_owned())
        );
        response["currentVideoEndpoint"]["watchEndpoint"]["videoId"] = json!("other");
        assert!(read("next", response).live_audience(&video).is_err());
    }

    /// Read the exact owner, ignore suggestions and verify both directions of subscription changes.
    // spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
    #[test]
    fn verifies_subscription_against_original_video_and_owner() {
        let video = valid(VideoId::try_from("video"));
        for (subscribe, path) in [
            (true, "subscription/subscribe"),
            (false, "subscription/unsubscribe"),
        ] {
            let channel = valid(read("next", next(CHANNEL, !subscribe)).channel(&video));
            assert_eq!(channel.name, "Author");
            assert_eq!(
                channel.avatar.as_deref(),
                Some("https://yt3.ggpht.com/avatar")
            );
            assert_eq!(channel.id(), CHANNEL);
            assert_eq!(channel.published.as_deref(), Some("Yesterday"));
            assert_eq!(channel.views.as_deref(), Some("90 views"));
            assert!(!format!("{channel:?}").contains("opaque"));
            for target in [CHANNEL, OTHER] {
                let mut written = false;
                let mut actions = Actions(|endpoint: &str, body: Value| {
                    if written {
                        assert_eq!(endpoint, "next");
                        assert_eq!(body, json!({"videoId":"video"}));
                        return Ok(next(target, subscribe));
                    }
                    assert_eq!(endpoint, path);
                    assert_eq!(body, json!({"channelIds":[CHANNEL],"params":""}));
                    written = true;
                    Ok(json!({}))
                });
                let result = actions.set_subscription(&channel, subscribe);
                assert!(written);
                if target == CHANNEL {
                    assert_eq!(valid(result).subscribed, subscribe);
                } else {
                    assert_eq!(result, Err(SourceError::InvalidResponse));
                }
            }
            assert_eq!(
                Actions(|_: &str, _| Err(SourceError::Unauthorized))
                    .set_subscription(&channel, subscribe),
                Err(SourceError::Unauthorized)
            );
            assert_eq!(
                read(path, json!({"status":"STATUS_FAILED"})).set_subscription(&channel, subscribe),
                Err(SourceError::InvalidResponse)
            );
        }
    }

    /// Neither missing state nor a conflicting ID can be repaired from another owner's button.
    // spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
    #[test]
    fn rejects_wrong_video_or_unconfirmed_owner() {
        let video = valid(VideoId::try_from("video"));
        let mut wrong = next(CHANNEL, true);
        wrong["currentVideoEndpoint"]["watchEndpoint"]["videoId"] = json!("foreign");
        assert_eq!(
            read("next", wrong).channel(&video),
            Err(SourceError::InvalidResponse)
        );
        for (key, value) in [
            ("subscribed", Value::Null),
            ("channelId", json!(OTHER)),
            ("enabled", json!(false)),
            (
                "serviceEndpoints",
                json!([{"subscribeEndpoint":{"channelIds":[OTHER]}}]),
            ),
        ] {
            let mut response = next(CHANNEL, false);
            let metadata = &mut response["contents"]["singleColumnWatchNextResults"]["results"]["results"]
                ["contents"][0]["itemSectionRenderer"]["contents"][0]["videoMetadataRenderer"];
            metadata["owner"]["videoOwnerRenderer"]["subscribeButton"]["subscribeButtonRenderer"]
                [key] = value;
            assert_eq!(
                read("next", response).channel(&video),
                Err(SourceError::InvalidResponse)
            );
        }
    }
}
