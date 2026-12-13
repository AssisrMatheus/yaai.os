//! Single-entry removal on the viewer's signed History grid.
//! spec: docs/specs/youtube-source.spec.md#remove-from-watch-history

use super::{AccessToken, Actions, SourceError, VideoId, YouTubeClient, array, text, unique};
use crate::tv::{Collection, VIDEO_TILE, home::continuation, post_tv, request_body};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Limit work on the serial account worker for cards outside the History grid.
const PAGE_LIMIT: usize = 12;

impl YouTubeClient {
    /// Remove a confirmed recording from the active viewer's watch history.
    /// A known History page cursor avoids rescanning earlier pages.
    ///
    /// # Errors
    /// Fails on missing or ambiguous entries, unconfirmed writes or transport errors.
    // spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    pub fn remove_from_history(
        &self,
        token: &AccessToken,
        video: &VideoId,
        history_cursor: Option<&str>,
    ) -> Result<(), SourceError> {
        // Only the internal menu lookup needs stable labels. Displayed feeds keep the viewer locale.
        Actions(|path: &str, payload| {
            let mut request = request_body(payload);
            let client = request
                .pointer_mut("/context/client")
                .and_then(Value::as_object_mut)
                .ok_or(SourceError::InvalidResponse)?;
            let _ = client.insert("hl".into(), json!("en"));
            post_tv(token, path, &request)
        })
        .remove_history(video, history_cursor)
    }
}

impl<F: FnMut(&str, Value) -> Result<Value, SourceError>> Actions<F> {
    /// Never use feedback from a recommendation, even if its video ID matches.
    // spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    fn remove_history(&mut self, video: &VideoId, cursor: Option<&str>) -> Result<(), SourceError> {
        let mut seen = BTreeSet::new();
        let mut payload = cursor.map_or_else(
            || Collection::History.browse(),
            |key| json!({"continuation":key}),
        );
        for _ in 0..PAGE_LIMIT {
            let page = self.request("browse", payload)?;
            let grid = page
                .pointer("/contents/tvBrowseRenderer/content/tvSurfaceContentRenderer/content/gridRenderer")
                .or_else(|| page.pointer("/continuationContents/gridContinuation"))
                .ok_or(SourceError::InvalidResponse)?;
            let mut matches = array(grid, "/items")?
                .iter()
                .filter_map(|item| item.get("tileRenderer"))
                .filter(|tile| targets(tile, video));
            if let Some(tile) = matches.next() {
                if matches.next().is_some() {
                    return Err(SourceError::InvalidResponse);
                }
                let token = removal_token(tile)?;
                let reply = self.request("feedback", json!({"feedbackTokens":[token]}))?;
                return match array(&reply, "/feedbackResponses")? {
                    [entry] if entry.get("isProcessed") == Some(&Value::Bool(true)) => Ok(()),
                    _ => Err(SourceError::InvalidResponse),
                };
            }
            let Some(next) = continuation(grid) else {
                break;
            };
            if cursor == Some(next.as_str()) || !seen.insert(next.clone()) {
                break;
            }
            payload = json!({"continuation":next});
        }
        Err(SourceError::InvalidResponse)
    }
}

/// Both playback and content IDs must identify the same recording if supplied.
fn targets(tile: &Value, video: &VideoId) -> bool {
    let selected = tile.pointer("/onSelectCommand/watchEndpoint/videoId");
    let content = tile.get("contentId");
    let id = video.as_str();
    tile.get("contentType")
        .is_none_or(|kind| kind == VIDEO_TILE)
        && selected.or(content).is_some_and(|value| value == id)
        && content.is_none_or(|value| value == id)
        && (selected.is_some() || tile.get("contentType").is_some())
        && tile.get("adInfo").is_none()
}

/// Only an explicitly named History removal action can supply a feedback token.
fn removal_token(tile: &Value) -> Result<&str, SourceError> {
    let entries = ["/menu", "/onLongPressCommand/showMenuCommand/menu"]
        .into_iter()
        .filter_map(|path| {
            tile.pointer(path)?
                .pointer("/menuRenderer/items")?
                .as_array()
        })
        .flatten()
        .filter_map(|item| item.get("menuServiceItemRenderer"))
        .filter(|item| {
            matches!(
                item.pointer("/icon/iconType").and_then(Value::as_str),
                Some("REMOVE_FROM_HISTORY" | "REMOVE_FROM_WATCH_HISTORY")
            ) || text(item.get("text")).is_some_and(|label| {
                label.eq_ignore_ascii_case("Remove from watch history")
                    || label.eq_ignore_ascii_case("Remove from history")
            })
        });
    let item = unique(entries)?;
    let direct = ["serviceEndpoint", "command"]
        .into_iter()
        .filter_map(|key| item.get(key));
    // Some TV clients put the command behind an inline confirmation sheet.
    let panel = item.pointer("/command/openPopupAction/popup/overlaySectionRenderer/overlay/overlayTwoPanelRenderer/actionPanel/overlayPanelRenderer/content/overlayPanelItemListRenderer/items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| row.pointer("/compactLinkRenderer/serviceEndpoint/commandExecutorCommand/commands")?.as_array())
        .flatten();
    let endpoint = unique(
        direct
            .chain(panel)
            .filter_map(|command| command.get("feedbackEndpoint")),
    )?;
    endpoint
        .get("feedbackToken")
        .and_then(Value::as_str)
        .filter(|token| !token.trim().is_empty() && token.len() <= 16_384)
        .ok_or(SourceError::InvalidResponse)
}

#[cfg(test)]
mod tests {
    use super::{Actions, VideoId, json};
    use serde_json::Value;

    /// A direct History tile plus a competing dismissal.
    fn tile(id: &str) -> Value {
        json!({"tileRenderer":{"contentType":"TILE_CONTENT_TYPE_VIDEO","contentId":id,
        "onSelectCommand":{"watchEndpoint":{"videoId":id}},
        "onLongPressCommand":{"showMenuCommand":{"menu":{"menuRenderer":{"items":[
            {"menuServiceItemRenderer":{"text":{"simpleText":"Not interested"},
                "serviceEndpoint":{"feedbackEndpoint":{"feedbackToken":"wrong"}}}},
            {"menuServiceItemRenderer":{"text":{"runs":[{"text":"Remove from watch history"}]},
                "serviceEndpoint":{"feedbackEndpoint":{"feedbackToken":id}}}}
        ]}}}}}})
    }

    /// A direct grid continuation cannot contribute nested menus as extra tiles.
    fn page(items: &Value) -> Value {
        json!({"continuationContents":{"gridContinuation":{"items":items}}})
    }

    /// spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    #[test]
    fn only_the_selected_history_entry_is_edited_once() {
        let mut calls = Vec::new();
        let mut provider = Actions(|path: &str, body: Value| {
            calls.push((path.to_owned(), body));
            Ok(match calls.len() {
                1 => serde_json::from_str(include_str!("../../../tests/fixtures/history.json"))
                    .expect("valid history fixture"),
                2 => page(&json!([tile("other"), tile("wanted")])),
                3 => json!({"feedbackResponses":[{"isProcessed":true}]}),
                _ => panic!("unexpected retry"),
            })
        });
        provider
            .remove_history(&VideoId::try_from("wanted").expect("valid video"), None)
            .expect("confirmed removal");
        assert_eq!(
            calls,
            [
                ("browse".to_owned(), json!({"browseId":"FEhistory"})),
                ("browse".to_owned(), json!({"continuation":"grid-next"})),
                ("feedback".to_owned(), json!({"feedbackTokens":["wanted"]})),
            ]
        );
    }

    /// spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    #[test]
    fn absent_ambiguous_and_unrelated_commands_never_write() {
        let mut conflict = tile("wanted");
        conflict["tileRenderer"]["contentId"] = json!("other");
        let mut dismissal = tile("wanted");
        let _ = dismissal["tileRenderer"]["onLongPressCommand"]["showMenuCommand"]["menu"]["menuRenderer"]
            ["items"]
            .as_array_mut()
            .expect("menu entries")
            .pop();
        for items in [
            json!([tile("other")]),
            json!([tile("wanted"), tile("wanted")]),
            json!([conflict]),
            json!([dismissal]),
        ] {
            let mut provider = Actions(|path: &str, _: Value| {
                assert_eq!(path, "browse");
                Ok(page(&items))
            });
            assert!(
                provider
                    .remove_history(&VideoId::try_from("wanted").expect("valid video"), None)
                    .is_err()
            );
        }
    }

    /// spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    #[test]
    fn repeated_history_cursors_stop_before_a_third_read() {
        let mut reads = 0;
        let mut provider = Actions(|path: &str, _: Value| {
            assert_eq!(path, "browse");
            reads += 1;
            Ok(
                json!({"continuationContents":{"gridContinuation":{"items":[],"continuations":[
                    {"nextContinuationData":{"continuation":"loop"}}
                ]}}}),
            )
        });
        assert!(
            provider
                .remove_history(&VideoId::try_from("wanted").expect("valid video"), None)
                .is_err()
        );
        assert_eq!(reads, 2);
    }

    /// spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    #[test]
    fn a_confirmation_panel_cannot_forward_other_feedback() {
        let mut selected = tile("wanted");
        let action = selected.pointer_mut("/tileRenderer/onLongPressCommand/showMenuCommand/menu/menuRenderer/items/1/menuServiceItemRenderer")
            .expect("removal action");
        let _ = action
            .as_object_mut()
            .expect("action fields")
            .remove("serviceEndpoint");
        let confirm = json!({"compactLinkRenderer":{"serviceEndpoint":{"commandExecutorCommand":{
            "commands":[{"feedbackEndpoint":{"feedbackToken":"single"}}]
        }}}});
        action["command"] = json!({"openPopupAction":{"popup":{"overlaySectionRenderer":{"overlay":{
            "overlayTwoPanelRenderer":{"actionPanel":{"overlayPanelRenderer":{"content":{
                "overlayPanelItemListRenderer":{"items":[confirm]}
            }}}}
        }}}}});
        let mut calls = 0;
        let mut provider = Actions(|path: &str, body: Value| {
            calls += 1;
            if path == "browse" {
                return Ok(page(&json!([selected])));
            }
            assert_eq!(path, "feedback");
            assert_eq!(body, json!({"feedbackTokens":["single"]}));
            Ok(json!({"feedbackResponses":[{"isProcessed":true}]}))
        });
        provider
            .remove_history(&VideoId::try_from("wanted").expect("valid video"), None)
            .expect("unique panel action");
        assert_eq!(calls, 2);
    }

    /// spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
    #[test]
    fn an_unconfirmed_edit_is_never_replayed() {
        let mut edits = 0;
        let mut provider = Actions(|path: &str, body: Value| {
            if path == "browse" {
                assert_eq!(body, json!({"continuation":"deep-page"}));
                return Ok(page(&json!([tile("wanted")])));
            }
            edits += 1;
            Ok(json!({"feedbackResponses":[{"isProcessed":false}]}))
        });
        assert!(
            provider
                .remove_history(
                    &VideoId::try_from("wanted").expect("valid video"),
                    Some("deep-page")
                )
                .is_err()
        );
        assert_eq!(edits, 1);
    }
}
