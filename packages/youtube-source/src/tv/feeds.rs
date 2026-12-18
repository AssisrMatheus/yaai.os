//! Signed-in TV search and subscription uploads. Only the requested result
//! list owns pagination. No menu or secondary shelf contributes candidates.
//! spec: docs/specs/youtube-source.spec.md#search-and-subscriptions

use super::{
    AccessToken, SourceError, VIDEO_TILE, Video, VideoPage, innertube, own_continuation, tile_video,
};
use crate::YouTubeClient;
use serde_json::{Value, json};

/// Account uploads tab used by the TV client.
const SUBSCRIPTIONS: &str = "FEsubscriptions";
/// `SmartTube`'s TV upload shelves contain three entries. Longer rows are
/// recommendations or Shorts, even when they carry playable video IDs.
const UPLOAD_ROW_SIZE: usize = 3;

impl YouTubeClient {
    /// Search `YouTube` for an explicit term, one signed-in TV page per call.
    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    /// # Errors
    /// Rejects blank input, failed authorization or requests and malformed results.
    pub fn search(
        &self,
        token: &AccessToken,
        term: &str,
        continuation: Option<&str>,
    ) -> Result<(VideoPage, Vec<SearchChannel>), SourceError> {
        Feed::Search(term).results(continuation, |path, payload| {
            innertube(token, path, payload)
        })
    }

    /// Read one page of uploads from the signed-in account's subscriptions.
    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    /// # Errors
    /// Rejects blank cursors, failed authorization or requests and malformed results.
    pub fn subscriptions(
        &self,
        token: &AccessToken,
        continuation: Option<&str>,
    ) -> Result<VideoPage, SourceError> {
        Feed::Subscriptions.load(continuation, |path, payload| {
            innertube(token, path, payload)
        })
    }
}

/// A single requested TV list.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
#[derive(Clone, Copy)]
enum Feed<'a> {
    /// Explicit viewer query.
    Search(&'a str),
    /// The account's uploads feed.
    Subscriptions,
}

impl Feed<'_> {
    /// Keep the initial and continuation requests on the same endpoint.
    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    fn load(
        self,
        cursor: Option<&str>,
        send: impl FnOnce(&str, Value) -> Result<Value, SourceError>,
    ) -> Result<VideoPage, SourceError> {
        self.results(cursor, send).map(|(videos, _)| videos)
    }

    /// Preserve channel hits separately so video positions stay playable.
    fn results(
        self,
        cursor: Option<&str>,
        send: impl FnOnce(&str, Value) -> Result<Value, SourceError>,
    ) -> Result<(VideoPage, Vec<SearchChannel>), SourceError> {
        if cursor.is_some_and(|c| c.trim().is_empty())
            || matches!(self, Self::Search(term) if term.trim().is_empty())
        {
            return Err(SourceError::InvalidQuery);
        }
        let path = match self {
            Self::Search(_) => "search",
            Self::Subscriptions => "browse",
        };
        let payload = match (cursor, self) {
            (Some(token), _) => json!({"continuation":token}),
            (None, Self::Search(term)) => json!({"query":term.trim()}),
            (None, Self::Subscriptions) => json!({"browseId":SUBSCRIPTIONS}),
        };
        let response = send(path, payload)?;
        match self {
            Self::Search(_) => search_page(&response, cursor.is_some()),
            Self::Subscriptions => {
                Ok((subscriptions_page(&response, cursor.is_some())?, Vec::new()))
            }
        }
    }
}

/// Accept only direct video tiles within a result list. INV-PRODUCT-001
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn video(item: &Value) -> Option<Video> {
    direct_video(item, false)
}

/// A music lockup is playable only in explicit search with a matching watch action.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn direct_video(item: &Value, search: bool) -> Option<Video> {
    let tile = item
        .get("tileRenderer")
        .or_else(|| item.get("lockupViewModel"))?;
    if tile.get("adInfo").is_some()
        || tile.get("adTrackingParams").is_some()
        || tile.get("isSponsored").is_some_and(|v| v == true)
    {
        return None;
    }
    match tile.get("contentType")?.as_str()? {
        VIDEO_TILE => tile_video(tile),
        "LOCKUP_CONTENT_TYPE_VIDEO" => lockup_video(tile),
        "LOCKUP_CONTENT_TYPE_MUSIC" if search && item.get("tileRenderer").is_none() => {
            lockup_video(tile).map(|mut entry| {
                entry.music = true;
                entry
            })
        }
        _ => None,
    }
}

/// The visible result and its primary watch action must name the same video.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn lockup_video(entry: &Value) -> Option<Video> {
    let id = entry.get("contentId")?.as_str()?;
    let target = entry
        .pointer("/rendererContext/commandContext/onTap/innertubeCommand/watchEndpoint/videoId")?;
    let title = entry
        .pointer("/metadata/lockupMetadataViewModel/title/content")?
        .as_str()?
        .trim();
    if target != id || title.is_empty() {
        return None;
    }
    let thumbnail = entry
        .pointer("/contentImage/thumbnailViewModel/image/sources")
        .and_then(Value::as_array)
        .and_then(|images| {
            images
                .iter()
                .rev()
                .filter_map(|image| image.get("url")?.as_str())
                .map(super::absolute_url)
                .find(|url| crate::approved_thumbnail(url))
        });
    let mut video = Video::new(
        crate::VideoId::try_from(id).ok()?,
        title.to_owned(),
        thumbnail,
    );
    lockup_labels(entry, &mut video);
    Some(video)
}

/// Text of each part in one metadata row, or nothing when a part is not plain text.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn row_parts(row: &Value) -> Option<Vec<String>> {
    row.get("metadataParts")?
        .as_array()?
        .iter()
        .map(|part| super::plain_label(part.pointer("/text/content")?.as_str()?))
        .collect()
}

/// Fill optional labels from the entry's own rows and its single thumbnail badge.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn lockup_labels(entry: &Value, video: &mut Video) {
    let mut badges = entry
        .pointer("/contentImage/thumbnailViewModel/overlays")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|overlay| {
            overlay
                .pointer("/thumbnailBottomOverlayViewModel/badges")?
                .as_array()
        })
        .flatten()
        .filter_map(|badge| badge.get("thumbnailBadgeViewModel"));
    if let (Some(badge), None) = (badges.next(), badges.next()) {
        let text = badge.get("text").and_then(Value::as_str);
        match badge.get("badgeStyle").and_then(Value::as_str) {
            Some("THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE") => video.live = true,
            Some("THUMBNAIL_OVERLAY_BADGE_STYLE_DEFAULT") => {
                video.duration = text
                    .and_then(super::plain_label)
                    .filter(|clock| super::is_clock(clock));
            }
            _ => {}
        }
    }
    let rows = entry
        .pointer("/metadata/lockupMetadataViewModel/metadata/contentMetadataViewModel/metadataRows")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let numeric = |label: &String| label.contains(char::is_numeric);
    if let Some([channel]) = rows.first().and_then(row_parts).as_deref() {
        video.channel = Some(channel.clone());
    }
    match (video.live, rows.get(1).and_then(row_parts).as_deref()) {
        (true, Some([audience])) if numeric(audience) => video.views = Some(audience.clone()),
        (false, Some([views, published])) if numeric(views) && numeric(published) => {
            video.views = Some(views.clone());
            video.published = Some(published.clone());
        }
        _ => {}
    }
}

/// Pair a result list with only its direct continuation.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn page(list: &Value, videos: Vec<Video>) -> VideoPage {
    let next_page_token = list
        .get("continuations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter_map(own_continuation)
        .find(|token| !token.trim().is_empty());
    VideoPage {
        videos,
        next_page_token,
    }
}

/// A horizontal list or standalone grid of uploads.
fn tiles(list: &Value, search: bool) -> Result<VideoPage, SourceError> {
    let items = list
        .get("items")
        .or_else(|| list.get("contents"))
        .and_then(Value::as_array)
        .ok_or(SourceError::InvalidResponse)?;
    Ok(page(
        list,
        items
            .iter()
            .filter_map(|item| direct_video(item, search))
            .collect(),
    ))
}

/// Read exactly the first search shelf, even when it is empty. INV-PRODUCT-001
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn search_page(
    response: &Value,
    more: bool,
) -> Result<(VideoPage, Vec<SearchChannel>), SourceError> {
    if more {
        let list = response
            .pointer("/continuationContents/horizontalListContinuation")
            .or_else(|| response.pointer("/continuationContents/gridContinuation"))
            .or_else(|| response.pointer(
                "/continuationContents/sectionListContinuation/contents/0/shelfRenderer/content/horizontalListRenderer"
            ))
            .ok_or(SourceError::InvalidResponse)?;
        return search_items(list);
    }
    let rows = response
        .pointer("/contents/sectionListRenderer/contents")
        .and_then(Value::as_array)
        .ok_or(SourceError::InvalidResponse)?;
    let first = match rows.as_slice() {
        [head, next, ..]
            if head.as_object().is_some_and(|row| row.len() == 1)
                && head
                    .pointer("/clusterShelfRenderer/clusters")
                    .is_some_and(Value::is_array) =>
        {
            Some(next)
        }
        _ => rows.first(),
    };
    let Some(list) =
        first.and_then(|row| row.pointer("/shelfRenderer/content/horizontalListRenderer"))
    else {
        return Ok((
            VideoPage {
                videos: Vec::new(),
                next_page_token: None,
            },
            Vec::new(),
        ));
    };
    search_items(list)
}

/// Length of a canonical channel identifier, prefix included.
const CHANNEL_ID_LENGTH: usize = 24;

/// The one identity check for both entry shapes, since the identifier is sent back as a signed browse target.
fn canonical_channel(id: &str) -> bool {
    id.starts_with("UC")
        && id.len() == CHANNEL_ID_LENGTH
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Verified, read-only browse target. This grants no subscription controls.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
#[derive(Debug)]
pub struct SearchChannel {
    /// Canonical channel identity, only built from a matching browse action.
    id: String,
    /// Display name from the result tile.
    pub title: String,
    /// Optional approved avatar.
    pub image: Option<String>,
}

impl SearchChannel {
    /// Identity for matching the selected search result.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Validate the entry independently of menus and recommendations.
    fn parse(item: &Value) -> Option<Self> {
        let Some(renderer) = item.get("tileRenderer") else {
            return Self::lockup(item.get("lockupViewModel")?);
        };
        let id = super::actions::identifier(renderer.get("contentId")).ok()?;
        if renderer.get("contentType")? != "TILE_CONTENT_TYPE_CHANNEL"
            || renderer.get("adInfo").is_some()
            || renderer.get("adTrackingParams").is_some()
            || renderer
                .get("isSponsored")
                .is_some_and(|flag| flag != false)
            || !canonical_channel(id)
            || renderer.pointer("/onSelectCommand/browseEndpoint/browseId")? != id
        {
            return None;
        }
        let title = super::text(renderer.pointer("/metadata/tileMetadataRenderer/title"))?;
        let image = renderer
            .pointer("/header/tileHeaderRenderer/thumbnail/thumbnails")
            .and_then(Value::as_array)
            .and_then(|images| {
                images
                    .iter()
                    .rev()
                    .filter_map(|image| image.get("url")?.as_str())
                    .map(super::absolute_url)
                    .find(|url| crate::approved_branding(url))
            });
        Some(Self {
            id: id.to_owned(),
            title,
            image,
        })
    }

    /// The newer entry shape, held to the same identity and sponsorship checks.
    fn lockup(entry: &Value) -> Option<Self> {
        let id = entry.get("contentId")?.as_str()?;
        if entry.get("contentType")? != "LOCKUP_CONTENT_TYPE_CHANNEL"
            || entry.get("adInfo").is_some()
            || entry.get("adTrackingParams").is_some()
            || entry.get("isSponsored").is_some_and(|flag| flag != false)
            || !canonical_channel(id)
            || entry.pointer(
                "/rendererContext/commandContext/onTap/innertubeCommand/browseEndpoint/browseId",
            )? != id
        {
            return None;
        }
        let title = super::plain_label(
            entry
                .pointer("/metadata/lockupMetadataViewModel/title/content")?
                .as_str()?,
        )?;
        let image = entry
            .pointer("/contentImage/thumbnailViewModel/image/sources")
            .and_then(Value::as_array)
            .and_then(|images| {
                images
                    .iter()
                    .rev()
                    .filter_map(|image| image.get("url")?.as_str())
                    .map(super::absolute_url)
                    .find(|url| crate::approved_branding(url))
            });
        Some(Self {
            id: id.to_owned(),
            title,
            image,
        })
    }
}

/// Both kinds share a direct list and its continuation.
fn search_items(list: &Value) -> Result<(VideoPage, Vec<SearchChannel>), SourceError> {
    let videos = tiles(list, true)?;
    let channels = list
        .get("items")
        .or_else(|| list.get("contents"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(SearchChannel::parse)
        .collect();
    Ok((videos, channels))
}

/// Select only the account's subscriptions surface, excluding channel tabs.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn subscriptions_surface(response: &Value) -> Option<&Value> {
    let root = response.pointer("/contents/tvBrowseRenderer/content")?;
    if let Some(surface) = root.pointer("/tvSurfaceContentRenderer/content") {
        return Some(surface);
    }
    root.pointer("/tvSecondaryNavRenderer/sections/0/tvSecondaryNavSectionRenderer/tabs")?
        .as_array()?
        .iter()
        .filter_map(|wrapper| {
            wrapper
                .get("tabRenderer")
                .or_else(|| wrapper.get("expandableTabRenderer"))
        })
        .find(|tab| {
            tab.get("tabIdentifier")
                .or_else(|| tab.pointer("/endpoint/browseEndpoint/browseId"))
                .and_then(Value::as_str)
                == Some(SUBSCRIPTIONS)
        })?
        .pointer("/content/tvSurfaceContentRenderer/content")
}

/// Mixed layouts use a large recommendation grid and smaller upload rows.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn uploads(list: &Value) -> Result<VideoPage, SourceError> {
    let rows = list
        .get("contents")
        .and_then(Value::as_array)
        .ok_or(SourceError::InvalidResponse)?;
    let videos = rows
        .iter()
        .filter_map(|row| row.get("shelfRenderer"))
        .filter(|shelf| shelf.get("headerRenderer").is_none() && shelf.get("title").is_none())
        .filter_map(|shelf| shelf.pointer("/content/horizontalListRenderer/items"))
        .filter_map(Value::as_array)
        .filter(|items| items.len() <= UPLOAD_ROW_SIZE)
        .flatten()
        .filter_map(video)
        .collect();
    Ok(page(list, videos))
}

/// Read standalone grids and modern section lists, including continuations.
/// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
fn subscriptions_page(response: &Value, more: bool) -> Result<VideoPage, SourceError> {
    let surface = if more {
        if let Some(list) = response.pointer("/continuationContents/sectionListContinuation") {
            return uploads(list);
        }
        if let Some(grid) = response.pointer("/continuationContents/gridContinuation") {
            return tiles(grid, false);
        }
        response.pointer("/continuationContents/tvSurfaceContentContinuation/content")
    } else {
        subscriptions_surface(response)
    }
    .ok_or(SourceError::InvalidResponse)?;
    if let Some(list) = surface.get("sectionListRenderer") {
        return uploads(list);
    }
    tiles(
        surface
            .get("gridRenderer")
            .ok_or(SourceError::InvalidResponse)?,
        false,
    )
}

#[cfg(test)]
mod tests {
    //! Reduced TV fixtures following `MediaServiceCore`'s search and browse samples.
    use super::*;

    /// A valid tile with a nested menu cursor that must never page the feed.
    fn tile(id: &str) -> Value {
        json!({"tileRenderer":{
            "contentType":"TILE_CONTENT_TYPE_VIDEO", "contentId":id,
            "metadata":{"tileMetadataRenderer":{"title":{"simpleText":id}}},
            "menu":{"continuationCommand":{"token":"not-a-page"}}
        }})
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn search_separates_verified_channels_from_video_positions() {
        let id = "UCurJsOc2S-CyK4T7jKIolIg";
        let mut channel = tile(id);
        let renderer = &mut channel["tileRenderer"];
        renderer["contentType"] = json!("TILE_CONTENT_TYPE_CHANNEL");
        renderer["onSelectCommand"] = json!({"browseEndpoint":{"browseId":id}});
        renderer["header"] = json!({"tileHeaderRenderer":{"thumbnail":{"thumbnails":[{"url":"//yt3.ggpht.com/avatar"}]}}});
        let mut wrong = channel.clone();
        wrong["tileRenderer"]["onSelectCommand"]["browseEndpoint"]["browseId"] = json!("other");
        let mut ad = channel.clone();
        ad["tileRenderer"]["isSponsored"] = json!(true);
        let list = json!({"items":[tile("before"), wrong, channel, ad, tile("after")]});
        let (videos, channels) = search_items(&list).unwrap();
        assert_eq!(ids(&videos), ["before", "after"]);
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0].id(), id);
        assert_eq!(
            channels[0].image.as_deref(),
            Some("https://yt3.ggpht.com/avatar")
        );
    }

    /// spec: docs/specs/youtube-source.spec.md#video-tile-labels
    #[test]
    fn lockups_carry_labels_and_channels_from_their_own_rows() {
        let rows = |second: Value| {
            json!({"contentMetadataViewModel":{"metadataRows":[
                {"metadataParts":[{"text":{"content":"NASA"}}]}, second
            ]}})
        };
        let entry = |style: &str, badge: &str, second: Value| {
            json!({"lockupViewModel":{
                "contentType":"LOCKUP_CONTENT_TYPE_VIDEO", "contentId":"first",
                "contentImage":{"thumbnailViewModel":{"overlays":[{"thumbnailBottomOverlayViewModel":{
                    "badges":[{"thumbnailBadgeViewModel":{"badgeStyle":style,"text":badge}}]
                }}]}},
                "metadata":{"lockupMetadataViewModel":{"title":{"content":"Flight"},"metadata":rows(second)}},
                "rendererContext":{"commandContext":{"onTap":{"innertubeCommand":{
                    "watchEndpoint":{"videoId":"first"}
                }}}}
            }})
        };
        let part = |text: &str| json!({"text":{"content":text}});
        let recording = video(&entry(
            "THUMBNAIL_OVERLAY_BADGE_STYLE_DEFAULT",
            "48:22",
            json!({"badges":[{"badgeViewModel":{"badgeText":"4K"}}],
                "metadataParts":[part("955K views"), part("Streamed 10 days ago")]}),
        ))
        .unwrap();
        assert_eq!(recording.channel.as_deref(), Some("NASA"));
        assert_eq!(recording.views.as_deref(), Some("955K views"));
        assert_eq!(recording.published.as_deref(), Some("Streamed 10 days ago"));
        assert_eq!(recording.duration.as_deref(), Some("48:22"));
        assert!(!recording.live);
        let live = video(&entry(
            "THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE",
            "LIVE",
            json!({"metadataParts":[part("12K watching")]}),
        ))
        .unwrap();
        assert!(live.live);
        assert_eq!(live.views.as_deref(), Some("12K watching"));
        assert_eq!(live.duration, None);
        let odd = video(&entry(
            "THUMBNAIL_OVERLAY_BADGE_STYLE_DEFAULT",
            "soon",
            json!({"metadataParts":[part("Premieres tomorrow")]}),
        ))
        .unwrap();
        assert_eq!((odd.views, odd.published, odd.duration), (None, None, None));

        let id = "UCLA_DiR1FfKNvjuUpBHmylQ";
        let channel = |target: &str| {
            json!({"lockupViewModel":{
                "contentType":"LOCKUP_CONTENT_TYPE_CHANNEL", "contentId":id,
                "contentImage":{"thumbnailViewModel":{"image":{"sources":[{"url":"//yt3.ggpht.com/avatar"}]}}},
                "metadata":{"lockupMetadataViewModel":{"title":{"content":"NASA"}}},
                "rendererContext":{"commandContext":{"onTap":{"innertubeCommand":{
                    "browseEndpoint":{"browseId":target}
                }}}}
            }})
        };
        let list = json!({"items":[channel("other"), channel(id)]});
        let (videos, channels) = search_items(&list).unwrap();
        assert_eq!(ids(&videos), Vec::<&str>::new());
        assert_eq!(channels.len(), 1);
        assert_eq!((channels[0].id(), channels[0].title.as_str()), (id, "NASA"));
        assert_eq!(
            channels[0].image.as_deref(),
            Some("https://yt3.ggpht.com/avatar")
        );
    }

    /// An ordinary horizontal shelf.
    fn shelf(items: &[Value]) -> Value {
        json!({"shelfRenderer":{"content":{"horizontalListRenderer":{"items":items}}}})
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn inv_product_001_lockups_require_matching_direct_video_actions() {
        let entry = |kind: &str, id: &str, sponsored: bool| {
            json!({"lockupViewModel":{
                "contentType":kind, "contentId":"first", "isSponsored":sponsored,
                "metadata":{"lockupMetadataViewModel":{"title":{"content":"Flight"}}},
                "rendererContext":{"commandContext":{"onTap":{"innertubeCommand":{
                    "watchEndpoint":{"videoId":id}
                }}}}
            }})
        };
        let kind = "LOCKUP_CONTENT_TYPE_VIDEO";
        assert_eq!(
            video(&entry(kind, "first", false)).map(|v| v.title),
            Some("Flight".into())
        );
        assert!(video(&entry(kind, "other", false)).is_none());
        assert!(video(&entry(kind, "first", true)).is_none());
        assert!(video(&entry("LOCKUP_CONTENT_TYPE_CHANNEL", "first", false)).is_none());
        let music = "LOCKUP_CONTENT_TYPE_MUSIC";
        let rows = shelf(&[
            entry(music, "first", false),
            entry(music, "other", false),
            entry(music, "first", true),
        ]);
        let list = &rows["shelfRenderer"]["content"]["horizontalListRenderer"];
        assert_eq!(ids(&tiles(list, true).unwrap()), ["first"]);
        assert!(tiles(list, true).unwrap().videos[0].music);
        assert!(!video(&entry(kind, "first", false)).unwrap().music);
        assert_eq!(ids(&tiles(list, false).unwrap()), Vec::<&str>::new());
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn inv_product_001_skip_only_one_leading_search_filter_cluster() {
        let results = |rows: Vec<Value>| {
            let response = json!({"contents":{"sectionListRenderer":{"contents":rows}}});
            search_page(&response, false).unwrap().0
        };
        let filters = json!({"clusterShelfRenderer":{"clusters":[tile("filter")]}});
        let hits = shelf(&[tile("match")]);
        let history = shelf(&[tile("history")]);
        assert_eq!(
            ids(&results(vec![
                filters.clone(),
                hits.clone(),
                history.clone()
            ])),
            ["match"]
        );
        for first in [
            shelf(&[]),
            json!({"other":{}}),
            json!({"clusterShelfRenderer":{}}),
            filters.clone(),
        ] {
            assert_eq!(
                ids(&results(vec![filters.clone(), first, history.clone()])),
                Vec::<&str>::new()
            );
        }
        assert_eq!(
            ids(&results(vec![json!({"other":{}}), hits])),
            Vec::<&str>::new()
        );
    }

    /// Identifiers expose provider order and any leaked promotions.
    fn ids(page: &VideoPage) -> Vec<&str> {
        page.videos.iter().map(|video| video.id.as_str()).collect()
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn inv_product_001_search_pages_only_the_first_shelf() {
        let search = Feed::Search("  A \"film\" & B  ");
        let page=search.load(None,|path,body|{
            assert_eq!(path,"search");
            assert_eq!(body,json!({"query":"A \"film\" & B"}));
            Ok(json!({"contents":{"sectionListRenderer":{"contents":[
                {"shelfRenderer":{"content":{"horizontalListRenderer":{
                    "items":[tile("first"),{"adSlotRenderer":tile("sponsored")},tile("bad/id"),
                        {"tileRenderer":{"contentType":"TILE_CONTENT_TYPE_CHANNEL"}},
                        {"tileRenderer":{"contentType":"TILE_CONTENT_TYPE_VIDEO","contentId":"paid","isSponsored":true,
                            "metadata":{"tileMetadataRenderer":{"title":{"simpleText":"ad"}}}}},
                        tile("last")],
                    "continuations":[{"nextContinuationData":{"continuation":"opaque+%3D"}}]
                }}}},
                shelf(&[tile("recommendation")])
            ]}}}))
        }).unwrap();
        assert_eq!(ids(&page), ["first", "last"]);
        assert_eq!(page.next_page_token.as_deref(), Some("opaque+%3D"));
        let more=search.load(page.next_page_token.as_deref(),|path,body|{
            assert_eq!(path,"search");
            assert_eq!(body,json!({"continuation":"opaque+%3D"}));
            Ok(json!({"continuationContents":{"horizontalListContinuation":{"items":[tile("next")]}}}))
        }).unwrap();
        assert_eq!(ids(&more), ["next"]);
        assert_eq!(more.next_page_token, None);
        let section = json!({"continuationContents":{"sectionListContinuation":{"contents":[
            shelf(&[tile("continued")]), shelf(&[tile("unrelated")])
        ]}}});
        let page = search_page(&section, true).unwrap().0;
        assert_eq!(ids(&page), ["continued"]);
        assert_eq!(page.next_page_token, None);
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn inv_product_001_subscriptions_omit_the_recommendation_grid_and_other_tabs() {
        let page=Feed::Subscriptions.load(None,|path,body|{
            assert_eq!(path,"browse");
            assert_eq!(body,json!({"browseId":"FEsubscriptions"}));
            let sections = json!({
                "contents":[
                    {"gridRenderer":{"items":[tile("suggested")]}},
                    shelf(&[tile("a"),tile("b"),tile("c")]),
                    shelf(&[tile("long"),tile("x"),tile("y"),tile("z")]),
                    {"shelfRenderer":{"title":{"simpleText":"Recommended"},
                        "content":{"horizontalListRenderer":{"items":[tile("ad")]}}}},
                    {"promoShelfRenderer":tile("promotion")},
                    shelf(&[tile("d")])
                ],
                "continuations":[{"nextContinuationData":{"continuation":"more-uploads"}}]
            });
            let tabs=json!([
                {"tabRenderer":{"tabIdentifier":"other","content":{"tvSurfaceContentRenderer":{
                    "content":{"gridRenderer":{"items":[tile("other")]}}
                }}}},
                {"tabRenderer":{"tabIdentifier":"FEsubscriptions","selected":true,
                    "content":{"tvSurfaceContentRenderer":{"content":{"sectionListRenderer":sections}}}}}
            ]);
            Ok(json!({"contents":{"tvBrowseRenderer":{"content":{"tvSecondaryNavRenderer":{
                "sections":[{"tvSecondaryNavSectionRenderer":{"tabs":tabs}}]
            }}}}}))
        }).unwrap();
        assert_eq!(ids(&page), ["a", "b", "c", "d"]);
        assert_eq!(page.next_page_token.as_deref(), Some("more-uploads"));
        let more = Feed::Subscriptions
            .load(page.next_page_token.as_deref(), |path, body| {
                assert_eq!(path, "browse");
                assert_eq!(body, json!({"continuation":"more-uploads"}));
                Ok(json!({"continuationContents":{"sectionListContinuation":{
                    "contents":[shelf(&[tile("e"),tile("f")])]
                }}}))
            })
            .unwrap();
        assert_eq!(ids(&more), ["e", "f"]);
        assert_eq!(more.next_page_token, None);
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn standalone_subscription_grid_follows_only_its_own_cursor() {
        let page=Feed::Subscriptions.load(None,|_,_|Ok(json!({
            "contents":{"tvBrowseRenderer":{"content":{"tvSurfaceContentRenderer":{"content":{
                "gridRenderer":{"items":[tile("song")],"continuations":[{"nextContinuationData":{"continuation":"grid"}}]}
            }}}}}
        }))).unwrap();
        assert_eq!(ids(&page), ["song"]);
        assert_eq!(page.next_page_token.as_deref(), Some("grid"));
        let end = Feed::Subscriptions
            .load(page.next_page_token.as_deref(), |_, _| {
                Ok(json!({
                    "continuationContents":{"gridContinuation":{"contents":[]}}
                }))
            })
            .unwrap();
        assert_eq!(end.videos, []);
        assert_eq!(end.next_page_token, None);
    }

    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    #[test]
    fn rejects_blank_input_before_dispatch_and_preserves_provider_failures() {
        assert_eq!(
            Feed::Search("  ").load(None, |_, _| panic!("Blank query sent")),
            Err(SourceError::InvalidQuery)
        );
        for feed in [Feed::Search("film"), Feed::Subscriptions] {
            assert_eq!(
                feed.load(Some(" "), |_, _| panic!("Blank cursor sent")),
                Err(SourceError::InvalidQuery)
            );
            assert_eq!(
                feed.load(None, |_, _| Err(SourceError::Unauthorized)),
                Err(SourceError::Unauthorized)
            );
            assert_eq!(
                feed.load(None, |_, _| Ok(json!({}))),
                Err(SourceError::InvalidResponse)
            );
            assert_eq!(
                feed.load(Some("next"), |_, _| Ok(json!({"contents":{}}))),
                Err(SourceError::InvalidResponse)
            );
        }
    }
}
