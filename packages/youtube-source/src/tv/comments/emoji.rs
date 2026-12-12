//! Keep the full accessible text even if inline artwork cannot load.
//! spec: docs/specs/youtube-source.spec.md#comments

use super::{Value, non_blank_str, plain_or_rich_text};
use crate::tv::chat::image;

/// Limit artwork independently of comment length.
const MAX_IMAGES: usize = 64;

/// Text fragments for a comment with at least one supported inline image.
#[derive(Clone, Eq, PartialEq, serde::Serialize)]
pub(super) struct Run {
    /// Text or an accessible image label.
    text: String,
    /// Public image URL when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
}

/// Split only at supported images so long sequences of plain runs stay compact.
fn append_image(runs: &mut Vec<Run>, before: &str, label: &str, url: String) {
    if !before.is_empty() {
        runs.push(Run {
            text: before.to_owned(),
            image: None,
        });
    }
    runs.push(Run {
        text: label.to_owned(),
        image: Some(url),
    });
}

/// Keep the body-only fast path for comments without native artwork.
fn finish(mut runs: Vec<Run>, suffix: &str) -> Vec<Run> {
    if !runs.is_empty() && !suffix.is_empty() {
        runs.push(Run {
            text: suffix.to_owned(),
            image: None,
        });
    }
    runs
}

/// Preserve literal Unicode and use the provider's shortcut for opaque custom ids.
fn label(emoji: &Value) -> Option<&str> {
    let id = emoji.get("emojiId").and_then(non_blank_str);
    id.filter(|text| !text.is_ascii())
        .or_else(|| emoji.pointer("/shortcuts/0").and_then(non_blank_str))
        .or_else(|| {
            emoji
                .pointer("/image/accessibility/accessibilityData/label")
                .and_then(non_blank_str)
        })
        .or(id)
}

/// Decode a classic renderer or the content of a modern comment entity.
pub(super) fn body(content: &Value) -> Option<(String, Vec<Run>)> {
    let Some(parts) = content
        .get("runs")
        .and_then(Value::as_array)
        .filter(|parts| !parts.is_empty())
    else {
        let text = plain_or_rich_text(content)?;
        let runs = attachments(content, &text);
        return Some((text, runs));
    };
    let mut body = String::new();
    let mut runs = Vec::new();
    let mut pending = 0;
    let mut remaining = MAX_IMAGES;
    for part in parts {
        if let Some(text) = part.get("text").and_then(Value::as_str) {
            body.push_str(text);
        } else if let Some(emoji) = part.get("emoji")
            && let Some(text) = label(emoji)
        {
            let start = body.len();
            body.push_str(text);
            if remaining > 0
                && (emoji.get("isCustomEmoji").and_then(Value::as_bool) == Some(true)
                    || emoji
                        .get("emojiId")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_ascii))
                && let Some(url) = emoji.get("image").and_then(image)
            {
                append_image(&mut runs, body.get(pending..start)?, text, url);
                pending = body.len();
                remaining = remaining.saturating_sub(1);
            }
        }
    }
    if body.trim().is_empty() {
        return None;
    }
    let runs = finish(runs, body.get(pending..)?);
    Some((body, runs))
}

/// Reject an offset inside a surrogate pair or beyond the end of the text.
fn split_utf16(text: &str, mut units: u64) -> Option<(&str, &str)> {
    let mut chars = text.chars();
    while units > 0 {
        units = units.checked_sub(u64::try_from(chars.next()?.len_utf16()).ok()?)?;
    }
    text.split_at_checked(text.len().checked_sub(chars.as_str().len())?)
}

/// Modern image attachments replace ordered, non-overlapping UTF-16 ranges.
/// Invalid metadata leaves its corresponding text untouched.
fn attachments(content: &Value, text: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut rest = text;
    let mut offset = 0;
    for item in content
        .get("attachmentRuns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_IMAGES)
    {
        let Some(url) = item
            .pointer("/element/type/imageType/image")
            .and_then(image)
        else {
            continue;
        };
        let Some(start) = item.get("startIndex").and_then(Value::as_u64) else {
            continue;
        };
        let Some(length) = item
            .get("length")
            .and_then(Value::as_u64)
            .filter(|length| *length > 0)
        else {
            continue;
        };
        let Some((before, tail)) = start
            .checked_sub(offset)
            .and_then(|units| split_utf16(rest, units))
        else {
            continue;
        };
        let Some((label, suffix)) = split_utf16(tail, length) else {
            continue;
        };
        append_image(&mut runs, before, label, url);
        offset = start.saturating_add(length);
        rest = suffix;
    }
    finish(runs, rest)
}
