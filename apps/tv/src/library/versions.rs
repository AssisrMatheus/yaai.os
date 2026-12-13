//! Direct files available for the current title, never persisted or logged.
//! spec: docs/specs/tv-library.spec.md#direct-versions
use super::{Stream, TextFile, jellyfin::ActiveMedia};
use yaai_jellyfin_source::timeline::Timeline;

/// No credentials: the selected file uses the same session's transport header.
pub struct Version {
    /// Known video height in pixels, independent of the presentation label.
    pub height: Option<u32>,
    /// Short technical details only, without filenames or server addresses.
    pub detail: String,
    /// Approved same-origin direct stream.
    pub url: String,
    /// Require audio when the selected version declares it.
    pub expects_audio: bool,
    /// Sidecars belonging to this file alone.
    pub files: Vec<TextFile>,
    /// Jellyfin binds progress and subtitle requests to a particular source.
    pub reporting: Option<Box<(ActiveMedia, Timeline)>>,
}

impl std::fmt::Debug for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Version([redacted])")
    }
}

impl Version {
    /// Capture the file-specific subset without copying a token or browse state.
    #[must_use]
    pub fn from_stream(
        stream: &Stream,
        height: Option<u32>,
        detail: String,
        reporting: Option<Box<(ActiveMedia, Timeline)>>,
    ) -> Self {
        Self {
            height,
            detail,
            url: stream.url.clone(),
            expects_audio: stream.expects_audio,
            files: stream.files.clone(),
            reporting,
        }
    }
}

/// Keep only short technical tokens. Do not fall back to a display title or file path.
fn token(text: &str) -> bool {
    (1..=20).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
}

/// A missing field is unknown, never a reason to invent a resolution.
#[must_use]
pub fn detail<'a>(
    height: Option<u32>,
    codec: Option<&str>,
    range: Option<&str>,
    languages: impl Iterator<Item = &'a str>,
) -> String {
    let mut parts = Vec::new();
    if let Some(lines) = height.filter(|n| *n > 0) {
        parts.push(format!("{lines}p"));
    }
    for field in [codec, range].into_iter().flatten().filter(|s| token(s)) {
        parts.push(field.to_ascii_uppercase());
    }
    let mut audio = Vec::new();
    for tag in languages.filter(|s| token(s)) {
        let language = tag.to_ascii_uppercase();
        if !audio.contains(&language) {
            audio.push(language);
            if audio.len() == 3 {
                break;
            }
        }
    }
    if !audio.is_empty() {
        parts.push(audio.join("/"));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::detail;
    /// spec: docs/specs/tv-library.spec.md#direct-versions
    #[test]
    fn technical_fields_are_bounded_and_do_not_show_paths() {
        assert_eq!(
            detail(
                Some(2160),
                Some("hevc"),
                Some("HDR10"),
                ["en", "EN", "ja", "fr", "de"].into_iter()
            ),
            "2160p · HEVC · HDR10 · EN/JA/FR"
        );
        assert_eq!(
            detail(
                None,
                Some("http://invalid"),
                Some("/folder"),
                ["bad\nline"].into_iter()
            ),
            ""
        );
    }
}
