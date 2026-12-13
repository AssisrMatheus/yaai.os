//! Incremental XMLTV decoder. Skip stations outside the lineup and discard ended listings.
//! spec: docs/specs/live-tv.spec.md#sources

use jiff::Timestamp;
use std::{collections::HashMap, io::Read};
use xml::{
    attribute::OwnedAttribute,
    reader::{ParserConfig, XmlEvent},
};

use super::{Channel, FAILED, Programme, Schedule};

/// Limit decoded listings on receivers where the player shares process memory.
const GUIDE_BUDGET: usize = if cfg!(target_os = "android") { 32 } else { 96 } * 1024 * 1024;
/// Restrict XML nesting before an untrusted feed can grow the parser stack.
const DEPTH_LIMIT: usize = 32;

/// Accept explicit UTC offsets and the XMLTV default of UTC.
fn timestamp(value: &str) -> Option<i64> {
    if value.len() == 14 {
        return jiff::civil::DateTime::strptime("%Y%m%d%H%M%S", value)
            .ok()?
            .to_zoned(jiff::tz::TimeZone::UTC)
            .ok()
            .map(|t| t.timestamp().as_second());
    }
    Timestamp::strptime("%Y%m%d%H%M%S %z", value)
        .ok()
        .map(Timestamp::as_second)
}

/// Resolve a guide entry to all matching stations and check its interval.
fn programme<'a>(
    attrs: &[OwnedAttribute],
    ids: &'a HashMap<String, Vec<&'a str>>,
    now: i64,
) -> Option<(&'a Vec<&'a str>, Programme)> {
    let get = |key| {
        attrs
            .iter()
            .find(|a| a.name.local_name == key)
            .map(|a| a.value.as_str())
    };
    let stations = ids.get(&get("channel")?.to_lowercase())?;
    let start = timestamp(get("start")?)?;
    let end = timestamp(get("stop")?)?;
    if end <= start || end <= now {
        return None;
    }
    Some((
        stations,
        Programme {
            start,
            end,
            ..Programme::default()
        },
    ))
}

/// Approximate the retained row plus its owned text.
fn cost(show: &Programme) -> usize {
    size_of::<Programme>()
        .saturating_add(show.title.len())
        .saturating_add(show.description.len())
}

/// Shorten the horizon uniformly on very large feeds so channels at the end
/// of a regional list still have current listings.
struct Listings {
    /// Accepted programmes per station.
    grid: Schedule,
    /// Maximum remaining row and text storage.
    remaining: usize,
    /// Latest start currently accepted.
    horizon: i64,
}

impl Listings {
    /// Reduce the future window only under memory pressure.
    fn insert(&mut self, stations: &[&str], show: &Programme, now: i64) -> Result<(), String> {
        const WINDOWS: [i64; 6] = [72, 24, 12, 6, 2, 0];
        if show.title.is_empty() {
            return Ok(());
        }
        let bytes = cost(show).saturating_mul(stations.len());
        while show.start <= self.horizon && bytes > self.remaining {
            self.horizon = WINDOWS
                .iter()
                .map(|hours| now.saturating_add(hours.saturating_mul(3600)))
                .find(|&cutoff| cutoff < self.horizon)
                .ok_or(FAILED)?;
            for entries in self.grid.values_mut() {
                entries.retain(|entry| {
                    if entry.start <= self.horizon {
                        return true;
                    }
                    self.remaining = self.remaining.saturating_add(cost(entry));
                    false
                });
                entries.shrink_to_fit();
            }
        }
        if show.start <= self.horizon {
            self.remaining = self.remaining.saturating_sub(bytes);
            for &station in stations {
                self.grid
                    .entry(station.to_owned())
                    .or_default()
                    .push(show.clone());
            }
        }
        Ok(())
    }
}

/// Process XML events independently of the number of unrelated channels.
pub(super) fn parse(reader: impl Read, channels: &[Channel], now: i64) -> Result<Schedule, String> {
    decode(reader, channels, now, GUIDE_BUDGET)
}

/// Read only entries within the supplied storage allowance.
fn decode(
    reader: impl Read,
    channels: &[Channel],
    now: i64,
    budget: usize,
) -> Result<Schedule, String> {
    let mut ids: HashMap<String, Vec<&str>> = HashMap::new();
    for channel in channels {
        if channel.guide_ids.is_empty() {
            ids.entry(channel.name.to_lowercase())
                .or_default()
                .push(&channel.id);
        }
        for id in &channel.guide_ids {
            ids.entry(id.to_lowercase()).or_default().push(&channel.id);
        }
    }
    let mut listings = Listings {
        remaining: budget,
        grid: Schedule::new(),
        horizon: i64::MAX,
    };
    let mut current = None;
    let mut element = None;
    let mut depth = 0usize;
    let events = ParserConfig::new()
        .trim_whitespace(true)
        .max_entity_expansion_depth(2)
        .max_entity_expansion_length(4096)
        .max_attributes(64)
        .max_data_length(256 * 1024)
        .max_attribute_length(16 * 1024)
        .max_name_length(1024)
        .create_reader(reader);
    for event in events {
        match event.map_err(|_| FAILED)? {
            XmlEvent::StartElement {
                name, attributes, ..
            } => {
                depth = depth.saturating_add(1);
                if depth > DEPTH_LIMIT || (depth == 1 && name.local_name != "tv") {
                    return Err(FAILED.into());
                }
                if name.local_name == "programme" {
                    current = programme(&attributes, &ids, now);
                }
                element = Some(name.local_name);
            }
            XmlEvent::Characters(text) | XmlEvent::CData(text) => {
                if let Some((_, show)) = &mut current {
                    match element.as_deref() {
                        Some("title") if show.title.is_empty() => {
                            show.title = super::titles::readable(&text);
                        }
                        Some("desc") if show.description.is_empty() => show.description = text,
                        _ => {}
                    }
                }
            }
            XmlEvent::EndElement { name } => {
                depth = depth.saturating_sub(1);
                if name.local_name == "programme"
                    && let Some((stations, show)) = current.take()
                {
                    listings.insert(stations, &show, now)?;
                }
                element = None;
            }
            XmlEvent::StartDocument { .. }
            | XmlEvent::EndDocument
            | XmlEvent::ProcessingInstruction { .. }
            | XmlEvent::Comment(_)
            | XmlEvent::Whitespace(_) => {}
        }
    }
    for entries in listings.grid.values_mut() {
        entries.sort_by_key(|p| p.start);
        let mut end = i64::MIN;
        entries.retain(|show| {
            if show.start < end {
                return false;
            }
            end = show.end;
            true
        });
    }
    Ok(listings.grid)
}

#[cfg(test)]
mod tests {
    //! Keep current programming across regions when memory runs low.
    use super::{Channel, Programme, decode};

    #[test]
    fn pressure_evicts_distant_shows_before_current_programmes() {
        let xml = r#"<tv>
            <programme channel="a" start="19700101000000" stop="19700101010000"><title>A</title></programme>
            <programme channel="a" start="19700103000000" stop="19700103010000"><title>Later</title></programme>
            <programme channel="b" start="19700101000000" stop="19700101010000"><title>B</title></programme>
        </tv>"#;
        let lineup = ["a", "b"].map(|id| Channel {
            id: id.into(),
            guide_ids: vec![id.into()],
            ..Channel::default()
        });
        let budget = size_of::<Programme>().saturating_mul(2).saturating_add(6);
        let grid = decode(xml.as_bytes(), &lineup, 0, budget).unwrap_or_default();
        for id in ["a", "b"] {
            assert!(grid.get(id).is_some_and(
                |shows| shows.len() == 1 && shows.first().is_some_and(|p| p.start == 0)
            ));
        }
    }
}
