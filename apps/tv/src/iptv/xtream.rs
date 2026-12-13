//! Xtream requests and incremental catalog decoding.
//! spec: docs/specs/live-tv.spec.md#sources

use reqwest::Url;
use serde::de::{Deserializer, SeqAccess, Visitor};
use serde_json::Value;
use std::{collections::HashMap, fmt, io::Read};

use super::{
    Channel, Collection, EXPIRED, FAILED, Source, fetch,
    lineup::{Lineup, Metadata},
    web,
};

/// Xtream requires credential query pairs. Keep these requests private and uncached.
pub(super) fn endpoint(source: &Source, file: &str) -> Result<Url, String> {
    let mut url = web(source.url.trim()).ok_or(FAILED)?;
    url.set_query(None);
    url.set_fragment(None);
    let _ = url
        .path_segments_mut()
        .map_err(|()| FAILED)?
        .pop_if_empty()
        .push(file);
    let _ = url
        .query_pairs_mut()
        .append_pair("username", &source.username)
        .append_pair("password", &source.password);
    Ok(url)
}

/// Use the same private endpoint for account status, categories and streams.
fn request(source: &Source, action: Option<&str>) -> Result<impl Read, String> {
    let mut url = endpoint(source, "player_api.php")?;
    if let Some(action) = action {
        let _ = url.query_pairs_mut().append_pair("action", action);
    }
    fetch(url)
}

/// Accept both string and numeric provider identifiers.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
            None
        }
    }
}

/// Distinguish expired or disabled access from unusable server responses.
fn authenticate(account: &Value) -> Result<(), String> {
    let info = account.get("user_info").ok_or(FAILED)?;
    let status = info
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if matches!(
        status.to_ascii_lowercase().as_str(),
        "expired" | "disabled" | "banned"
    ) || info
        .get("auth")
        .is_some_and(|v| v == false || v == 0 || v == "0")
    {
        return Err(EXPIRED.into());
    }
    if !status.eq_ignore_ascii_case("active")
        && !info
            .get("auth")
            .is_some_and(|v| v == true || v == 1 || v == "1")
    {
        return Err(FAILED.into());
    }
    Ok(())
}

/// Bound the two small lookup documents separately from streamed channel lists.
fn lookup(source: &Source, action: Option<&str>) -> Result<Value, String> {
    const LOOKUP_LIMIT: u64 = 2 * 1024 * 1024;
    serde_json::from_reader(request(source, action)?.take(LOOKUP_LIMIT)).map_err(|_| FAILED.into())
}

/// A category outage should leave tuning available.
fn categories(source: &Source, collection: Collection) -> HashMap<String, String> {
    let action = match collection {
        Collection::Live => "get_live_categories",
        Collection::Movies => "get_vod_categories",
    };
    let Ok(Value::Array(rows)) = lookup(source, Some(action)) else {
        return HashMap::new();
    };
    rows.iter()
        .filter_map(|row| {
            Some((
                scalar(row.get("category_id")?)?,
                scalar(row.get("category_name")?)?,
            ))
        })
        .collect()
}

/// Decode one item at a time. The complete JSON array can be hundreds of megabytes.
struct Streams<'a> {
    /// Provider root with path-safe credentials appended.
    base: Url,
    /// Requested media kind.
    collection: Collection,
    /// Human-readable regional groups.
    groups: &'a HashMap<String, String>,
}

impl Streams<'_> {
    /// Map numeric stream identifiers only, never arbitrary provider path fragments.
    fn add(&self, row: &Value, lineup: &mut Lineup) -> Result<(), String> {
        let Some(name) = row
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            return Ok(());
        };
        let Some(id) = row
            .get("stream_id")
            .and_then(scalar)
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
        else {
            return Ok(());
        };
        let extension = match self.collection {
            Collection::Live => "ts",
            Collection::Movies => row
                .get("container_extension")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric()))
                .unwrap_or("mp4"),
        };
        let mut url = self.base.clone();
        let _ = url
            .path_segments_mut()
            .map_err(|()| FAILED)?
            .push(&format!("{id}.{extension}"));
        let group = row.get("category_id").and_then(scalar).unwrap_or_default();
        let text = |key: &str| {
            row.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        lineup.add(
            self.collection,
            name,
            self.groups.get(&group).unwrap_or(&group),
            Metadata {
                logo: text("stream_icon").unwrap_or_default(),
                guide_id: text("epg_channel_id").unwrap_or_default(),
                country: text("country_code")
                    .or_else(|| text("country"))
                    .unwrap_or_default(),
                language: text("language_code")
                    .or_else(|| text("language"))
                    .or_else(|| text("tvg-language"))
                    .unwrap_or_default(),
            },
            &url,
        )
    }
}

impl<'de> Visitor<'de> for Streams<'_> {
    type Value = Vec<Channel>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an array of streams")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut rows: A) -> Result<Self::Value, A::Error> {
        let mut lineup = Lineup::default();
        while let Some(row) = rows.next_element::<Value>()? {
            self.add(&row, &mut lineup)
                .map_err(serde::de::Error::custom)?;
        }
        Ok(lineup.finish(None))
    }
}

/// Authenticate, then load only the selected resource.
pub(super) fn load(
    source: &Source,
    origin: &Url,
    collection: Collection,
) -> Result<Vec<Channel>, String> {
    authenticate(&lookup(source, None)?)?;
    let groups = categories(source, collection);
    let (action, path) = match collection {
        Collection::Live => ("get_live_streams", "live"),
        Collection::Movies => ("get_vod_streams", "movie"),
    };
    let mut base = origin.clone();
    base.set_query(None);
    base.set_fragment(None);
    let _ = base
        .path_segments_mut()
        .map_err(|()| FAILED)?
        .pop_if_empty()
        .extend([path, &source.username, &source.password]);
    let mut json = serde_json::Deserializer::from_reader(request(source, Some(action))?);
    let channels = json
        .deserialize_seq(Streams {
            base,
            collection,
            groups: &groups,
        })
        .map_err(|_| FAILED)?;
    json.end().map_err(|_| FAILED)?;
    Ok(channels)
}

#[cfg(test)]
mod tests {
    //! Xtream wire-format fixtures.
    use super::{Collection, Deserializer, HashMap, Streams, authenticate, web};
    use serde_json::json;

    #[test]
    fn expired_access_is_distinct_from_broken_account_data() {
        assert_eq!(
            authenticate(&json!({"user_info":{"status":"Expired","auth":1}}))
                .err()
                .as_deref(),
            Some("expired")
        );
        assert_eq!(authenticate(&json!({})).err().as_deref(), Some("failed"));
        assert!(authenticate(&json!({"user_info":{"status":"Active","auth":"1"}})).is_ok());
    }

    #[test]
    fn streamed_catalogue_resolves_categories_and_movie_containers() {
        let rows = r#"[{"name":"Film","category_id":"5","stream_id":42,"container_extension":"mkv"},{"name":"Bad","stream_id":"../file"}]"#;
        let groups = HashMap::from([("5".into(), "Drama".into())]);
        let result = web("https://tv.example/movie/a/b")
            .and_then(|base| {
                let streams = Streams {
                    base,
                    collection: Collection::Movies,
                    groups: &groups,
                };
                serde_json::Deserializer::from_str(rows)
                    .deserialize_seq(streams)
                    .ok()
            })
            .unwrap_or_default();
        assert_eq!(result.len(), 1);
        assert_eq!(
            result.first().map(|film| film.group.as_str()),
            Some("Drama")
        );
        assert_eq!(
            result
                .first()
                .and_then(|film| film.variants.first())
                .map(|v| v.url.as_str()),
            Some("https://tv.example/movie/a/b/42.mkv")
        );
    }

    #[test]
    #[ignore = "Full-size VOD allocation regression, run explicitly on a development host"]
    fn streams_a_full_movie_catalogue_without_collapsing_repeated_titles() {
        use std::io::Read;
        const ROWS: usize = 162_593;
        const ENTRY: &[u8] = br#"{"name":"SAMPLE TITLE (2026)","category_id":"5","stream_id":42,"container_extension":"mkv","stream_icon":"https://tv.example/image/00001.png","language":"en"},"#;
        let bytes = ENTRY.len().saturating_mul(ROWS).saturating_sub(1);
        let body = ENTRY.repeat(ROWS);
        let data = b"["
            .as_slice()
            .chain(
                body.as_slice()
                    .take(u64::try_from(bytes).unwrap_or_default()),
            )
            .chain(b"]".as_slice());
        let groups = HashMap::from([("5".into(), "US | Drama".into())]);
        let result = web("https://tv.example/movie/a/b")
            .and_then(|base| {
                let streams = Streams {
                    base,
                    collection: Collection::Movies,
                    groups: &groups,
                };
                serde_json::Deserializer::from_reader(data)
                    .deserialize_seq(streams)
                    .ok()
            })
            .unwrap_or_default();
        assert_eq!(result.len(), ROWS);
        assert!(result.last().is_some_and(|row| row.language == "en"
            && row.category == "Drama"
            && row.region == "US"));
    }
}
