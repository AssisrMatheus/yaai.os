//! Fold provider entries into stable station groups while streaming an extended playlist.
//! spec: docs/specs/live-tv.spec.md#sources

use std::cmp::Reverse;
use std::collections::HashMap;
use std::io::{BufRead, Read};

use reqwest::Url;
use sha2::{Digest, Sha256};

use super::{Channel, Collection, FAILED, Variant, web};

/// Optional labels supplied on a single stream.
#[derive(Clone, Copy)]
pub(super) struct Metadata<'a> {
    /// Artwork URL.
    pub logo: &'a str,
    /// XMLTV key.
    pub guide_id: &'a str,
    /// Explicit provider region.
    pub country: &'a str,
    /// Explicit language, never inferred from location.
    pub language: &'a str,
}

/// Maximum metadata line or URL.
const LINE_LIMIT: u64 = 64 * 1024;
/// Bound provider-driven allocations on low-memory receivers.
const STREAM_LIMIT: usize = 250_000;
/// Limit retained text separately from row count for oversized provider labels and URLs.
const TEXT_LIMIT: usize = 128 * 1024 * 1024;

/// Separate only recognised quality markers. Country labels, +1 and station numbers survive.
fn identity(value: &str) -> (String, u16) {
    let mut quality = 0;
    let mut words = Vec::new();
    let upper = value
        .to_uppercase()
        .replace("FULL HD", "FHD")
        .replace("ULTRA HD", "UHD");
    for token in upper.split([' ', '\t', '[', ']', '(', ')', '|', ':', '_', '/']) {
        let rank = match token {
            "8K" | "4320P" => 4320,
            "4K" | "UHD" | "2160P" | "2160P60" => 2160,
            "FHD" | "1080P" | "1080I" | "1080P60" | "1080P50" => 1080,
            "HD" | "720P" | "720P60" | "720P50" => 720,
            "SD" | "480P" => 480,
            "" | "-" | "HEVC" | "H265" | "H.265" | "H264" | "H.264" => continue,
            _ => {
                words.push(token);
                continue;
            }
        };
        quality = quality.max(rank);
    }
    (words.join(" "), quality)
}

/// Group keys resolve to the original provider order, even when the best rendition comes last.
#[derive(Default)]
pub(super) struct Lineup {
    /// Position by canonical name and regional category.
    positions: HashMap<String, usize>,
    /// Provider-ordered groups.
    channels: Vec<Channel>,
    /// Accepted stream count, including alternatives.
    count: usize,
    /// Estimate retained provider text even when a category expands onto many rows.
    text: usize,
    /// A heading applies until the next heading or change of provider category.
    section: Option<(String, String)>,
}

impl Lineup {
    /// Add a validated stream. Movies stay independent even when titles coincide.
    pub(super) fn add(
        &mut self,
        collection: Collection,
        name: &str,
        group: &str,
        metadata: Metadata<'_>,
        url: &Url,
    ) -> Result<(), String> {
        if self
            .section
            .as_ref()
            .is_some_and(|(category, _)| category != group)
        {
            self.section = None;
        }
        if let Some(title) = super::titles::heading(name) {
            self.section = Some((group.to_owned(), title));
            return Ok(());
        }
        if self.count >= STREAM_LIMIT {
            return Err(FAILED.into());
        }
        self.count = self.count.saturating_add(1);
        let Metadata {
            logo,
            guide_id,
            country,
            language,
        } = metadata;
        let tagged = (!country.trim().is_empty()).then(|| format!("{} {group}", country.trim()));
        let key_group = tagged.as_deref().unwrap_or(group).trim();
        let section = self
            .section
            .as_ref()
            .map(|(_, title)| title.as_str())
            .unwrap_or_default();
        self.text = [
            name,
            name,
            key_group,
            key_group,
            logo,
            guide_id,
            language,
            section,
            section,
            url.as_str(),
        ]
        .iter()
        .fold(self.text, |sum, value| sum.saturating_add(value.len()));
        if self.text > TEXT_LIMIT {
            return Err(FAILED.into());
        }
        let (id, label) = match collection {
            Collection::Live => {
                let (station, quality) = identity(name);
                let (region, group_quality) = identity(key_group);
                let station = if station.is_empty() { name } else { &station };
                let label = if quality == 0 && group_quality > 0 {
                    format!("{name} {group_quality}p")
                } else {
                    name.into()
                };
                (format!("live:{}:{region}:{station}", region.len()), label)
            }
            Collection::Movies => (
                format!("vod:{:x}", Sha256::digest(url.as_str())),
                name.into(),
            ),
        };
        let position = (collection == Collection::Live).then(|| self.positions.entry(id.clone()));
        let append = || {
            let (region, category) = super::titles::filters(country, group, section, name);
            self.channels.push(Channel {
                id,
                name: name.into(),
                region,
                category,
                group: super::titles::group_label(key_group, section),
                logo: web(logo).map(String::from).unwrap_or_default(),
                variants: Vec::with_capacity(1),
                ..Channel::default()
            });
            self.channels.len().saturating_sub(1)
        };
        let position = match position {
            Some(entry) => *entry.or_insert_with(append),
            None => append(),
        };
        let channel = self.channels.get_mut(position).ok_or(FAILED)?;
        if channel.language.is_empty() {
            channel.language = if language.trim().is_empty() {
                super::titles::section_language(section).into()
            } else {
                super::titles::language(language)
            };
        }
        if !guide_id.is_empty() {
            channel.guide_ids.push(guide_id.into());
        }
        channel.variants.push(Variant {
            name: label,
            url: url.as_str().into(),
        });
        Ok(())
    }

    /// Prefer the highest declared quality and preserve source order on ties.
    pub(super) fn finish(mut self, guide_url: Option<String>) -> Vec<Channel> {
        for channel in &mut self.channels {
            channel.name = super::titles::readable(&channel.name);
            for variant in &mut channel.variants {
                variant.name = super::titles::readable(&variant.name);
            }
            if channel.variants.len() > 1 {
                channel.guide_ids.sort_unstable();
                channel.guide_ids.dedup();
                channel
                    .variants
                    .sort_by_cached_key(|v| Reverse(identity(&v.name).1));
                channel.variants.dedup_by(|a, b| a.url == b.url);
                if let Some(best) = channel.variants.first() {
                    channel.name.clone_from(&best.name);
                }
            }
        }
        if let Some(first) = self.channels.first_mut() {
            first.guide_url = guide_url;
        }
        self.channels
    }
}

/// Read quoted M3U attributes, preserving spaces and embedded commas.
fn attribute<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (_, tail) = line.split_once(key)?;
    let tail = tail.strip_prefix('=')?;
    if let Some(rest) = tail.strip_prefix('"') {
        Some(rest.split_once('"')?.0)
    } else {
        tail.split_ascii_whitespace().next()
    }
}

/// Find the first title separator outside quoted attributes.
fn metadata(line: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    let index = line.find(|ch| {
        if ch == '"' {
            quoted = !quoted;
        }
        ch == ',' && !quoted
    })?;
    let (attributes, title) = line.split_at(index);
    let title = title.strip_prefix(',')?.trim();
    let name = if title.is_empty() {
        attribute(attributes, "tvg-name")?
    } else {
        title
    };
    Some((attributes, name))
}

/// Positive EXTINF durations indicate finite media. Some servers also use -1 for movies.
fn kind(attributes: &str, url: &Url) -> Collection {
    let path = url.path().to_ascii_lowercase();
    let duration = attributes
        .split_ascii_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok());
    let group = attribute(attributes, "group-title").unwrap_or_default();
    if duration.is_some_and(|d| d > 0.0)
        || path.contains("/movie/")
        || path.contains("/series/")
        || [".mkv", ".mp4", ".avi", ".webm"]
            .iter()
            .any(|ext| path.ends_with(ext))
        || group
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("vod"))
    {
        Collection::Movies
    } else {
        Collection::Live
    }
}

/// Resolve relative paths against the playlist, discarding non-web streams.
fn resolve(base: &Url, value: &str) -> Option<Url> {
    base.join(value)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
}

/// Parse a playlist on the requesting worker, retaining only the selected collection.
pub(super) fn playlist(
    mut reader: impl BufRead,
    base: &Url,
    collection: Collection,
) -> Result<Vec<Channel>, String> {
    let mut lineup = Lineup::default();
    let mut line = String::new();
    let mut pending = None;
    let mut guide = None;
    let mut header = false;
    loop {
        line.clear();
        let bytes = reader
            .by_ref()
            .take(LINE_LIMIT)
            .read_line(&mut line)
            .map_err(|_| FAILED)?;
        if bytes == 0 {
            break;
        }
        if u64::try_from(bytes).map_err(|_| FAILED)? >= LINE_LIMIT {
            return Err(FAILED.into());
        }
        let text = line.trim_start_matches('\u{feff}').trim();
        if text.is_empty() {
            continue;
        }
        if let Some(attrs) = text.strip_prefix("#EXTM3U") {
            header = true;
            guide = ["url-tvg", "x-tvg-url", "tvg-url"]
                .iter()
                .find_map(|key| attribute(attrs, key))
                .and_then(|value| value.split(',').next())
                .and_then(|value| resolve(base, value.trim()))
                .map(String::from);
        } else if let Some(info) = text.strip_prefix("#EXTINF:") {
            pending = Some(info.to_owned());
        } else if !text.starts_with('#') {
            let info = pending.take();
            let Some(url) = resolve(base, text) else {
                continue;
            };
            // Plain playlists have no titles. Use a channel number rather
            // than exposing a potentially signed URL as the display label.
            let fallback;
            let (attrs, name) = if let Some(info) = info.as_deref() {
                let Some(entry) = metadata(info) else {
                    continue;
                };
                entry
            } else if web(text).is_some() {
                fallback = format!("#{}", lineup.count.saturating_add(1));
                ("", fallback.as_str())
            } else {
                continue;
            };
            if name.is_empty() || kind(attrs, &url) != collection {
                continue;
            }
            let group = attribute(attrs, "group-title").unwrap_or_default();
            lineup.add(
                collection,
                name,
                group,
                Metadata {
                    country: attribute(attrs, "tvg-country").unwrap_or_default(),
                    language: attribute(attrs, "tvg-language").unwrap_or_default(),
                    logo: attribute(attrs, "tvg-logo").unwrap_or_default(),
                    guide_id: attribute(attrs, "tvg-id").unwrap_or_default(),
                },
                &url,
            )?;
        }
    }
    if !header && lineup.channels.is_empty() {
        return Err(FAILED.into());
    }
    Ok(lineup.finish(guide))
}
