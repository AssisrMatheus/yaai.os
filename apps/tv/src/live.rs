//! Profile-scoped TV command runner. Only the serial TV executor enters this module.
//! spec: docs/specs/live-tv.spec.md#guide
use crate::guide::{Guide, Prefs, Reminder};
use crate::iptv::{self, Channel, Schedule, Source};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

/// Stations returned for one search term. The host shows fewer.
const MAX_STATION_MATCHES: usize = 100;

/// Stored only in the owner's private, excluded-from-backup directory.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    source: Source,
    prefs: Prefs,
}

/// Load results never share mutable state with navigation.
enum Loaded {
    Live(Vec<Channel>),
    Vod(Vec<Channel>),
    Schedule(Schedule),
}
type Reply = Result<Loaded, String>;

/// One outstanding job of each kind, with a hard limit across source changes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Live,
    Vod,
    Schedule,
}

struct Job {
    generation: u64,
    kind: Kind,
    receiver: mpsc::Receiver<Reply>,
}

/// A detached provider request cannot publish to another viewer.
#[derive(Default)]
struct Session {
    file: PathBuf,
    guide: Guide,
    source: Source,
    candidate: Option<Source>,
    jobs: Vec<Job>,
    generation: u64,
    pending: Option<Reminder>,
    last_refresh: i64,
    retry_station: String,
    /// Publish a cold Home request once the existing lineup job settles.
    home_pending: bool,
}

impl Session {
    /// Switch profiles without accepting late replies from a former viewer.
    fn select(&mut self, path: &Path) {
        if self.file == path {
            return;
        }
        let saved: Saved = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        *self = Self {
            file: path.to_owned(),
            source: saved.source,
            jobs: std::mem::take(&mut self.jobs),
            generation: self.generation.wrapping_add(1),
            ..Self::default()
        };
        self.guide.prefs = saved.prefs;
    }

    /// A failed write must leave the previous profile file intact.
    fn save(&self) -> bool {
        let tmp = self.file.with_extension("tmp");
        let saved = Saved {
            source: self.source.clone(),
            prefs: self.guide.prefs.clone(),
        };
        serde_json::to_vec(&saved).is_ok_and(|bytes| {
            std::fs::write(&tmp, bytes)
                .and_then(|()| std::fs::rename(tmp, &self.file))
                .is_ok()
        })
    }

    fn load(&mut self, kind: Kind, now: i64) -> bool {
        if self
            .jobs
            .iter()
            .any(|j| j.generation == self.generation && j.kind == kind)
        {
            return true;
        }
        if self.jobs.len() >= 3 {
            return false;
        }
        let source = self
            .candidate
            .as_ref()
            .filter(|_| kind == Kind::Live)
            .unwrap_or(&self.source)
            .clone();
        let channels = Arc::clone(&self.guide.live);
        let (tx, receiver) = mpsc::sync_channel(1);
        if std::thread::Builder::new()
            .spawn(move || {
                let result = match kind {
                    Kind::Live => iptv::live(&source).map(Loaded::Live),
                    Kind::Vod => iptv::vod(&source).map(Loaded::Vod),
                    Kind::Schedule => iptv::schedule(&source, &channels, now).map(Loaded::Schedule),
                };
                let _ = tx.send(result);
            })
            .is_err()
        {
            return false;
        }
        self.jobs.push(Job {
            generation: self.generation,
            kind,
            receiver,
        });
        true
    }

    /// Drain one completion per tick to keep queued input responsive.
    fn receive(&mut self, now: i64) -> Option<String> {
        let (index, result) =
            self.jobs
                .iter()
                .enumerate()
                .find_map(|(i, job)| match job.receiver.try_recv() {
                    Ok(value) => Some((i, value)),
                    Err(mpsc::TryRecvError::Disconnected) => Some((i, Err("failed".into()))),
                    Err(mpsc::TryRecvError::Empty) => None,
                })?;
        let job = self.jobs.swap_remove(index);
        if job.generation != self.generation {
            return None;
        }
        let mut effect = String::new();
        match result {
            Ok(Loaded::Live(rows)) => {
                if let Some(source) = self.candidate.take() {
                    let changed =
                        source.url != self.source.url || source.username != self.source.username;
                    let old_source = std::mem::replace(&mut self.source, source);
                    let old_guide = std::mem::take(&mut self.guide);
                    if !changed {
                        self.guide.prefs = old_guide.prefs.clone();
                    }
                    if !self.save() {
                        self.source = old_source;
                        self.guide = old_guide;
                        return Some("storage".into());
                    }
                    // Requests made during validation still belong to the old account.
                    self.generation = self.generation.wrapping_add(1);
                    self.pending = None;
                    self.retry_station.clear();
                    effect = "replaced".into();
                    let _ = self.guide.update("open", now);
                }
                self.guide.live = Arc::new(rows);
                self.last_refresh = now;
                let _ = self.load(Kind::Schedule, now);
            }
            Ok(Loaded::Vod(rows)) => self.guide.vod = Arc::new(rows),
            Ok(Loaded::Schedule(data)) => {
                self.guide.schedule = Arc::new(data);
                let _ = self.guide.update("schedule", now);
                return Some(String::new());
            }
            Err(error) => {
                if job.kind == Kind::Live && self.candidate.take().is_some() {
                    return Some(
                        if error == "expired" {
                            "denied"
                        } else {
                            "invalid"
                        }
                        .into(),
                    );
                }
                if job.kind == Kind::Vod {
                    return Some("movies".into());
                }
                return Some(if job.kind == Kind::Schedule {
                    "listings".into()
                } else {
                    error
                });
            }
        }
        let _ = self.guide.update("loaded", now);
        Some(effect)
    }

    /// At most one prompt. A dismissed or already-watched airing stays dismissed after restart.
    fn due(&mut self, now: i64) -> Option<Reminder> {
        if self.pending.is_some() || self.guide.live.is_empty() {
            return None;
        }
        let index = self
            .guide
            .prefs
            .reminders
            .iter()
            .position(|r| r.start <= now)?;
        let reminder = self.guide.prefs.reminders.remove(index);
        if reminder.end <= now || reminder.id == self.guide.playing {
            let _ = self.save();
            return None;
        }
        self.pending = Some(reminder.clone());
        Some(reminder)
    }

    fn tune(&mut self, token: &str, now: i64) -> Option<Value> {
        let mut parts = token.split(':');
        let live = match parts.next()? {
            "live" => true,
            "vod" => false,
            _ => return None,
        };
        let rows = if live {
            &self.guide.live
        } else {
            &self.guide.vod
        };
        let channel = rows.get(parts.next()?.parse::<usize>().ok()?)?;
        let variant = channel.variants.get(parts.next()?.parse::<usize>().ok()?)?;
        self.retry_station.clear();
        self.guide.playing = if live {
            channel.id.clone()
        } else {
            String::new()
        };
        Some(
            json!({"effect":"tune","url":variant.url,"name":channel.name,"live":live,
            "programme":self.programme(now)}),
        )
    }

    fn programme(&self, now: i64) -> Value {
        let Some(rows) = self.guide.schedule.get(&self.guide.playing) else {
            return Value::Null;
        };
        let Some(row) = rows
            .get(rows.partition_point(|p| p.end <= now))
            .filter(|p| p.start <= now)
        else {
            return Value::Null;
        };
        json!({"title":row.title,"start":row.start,"end":row.end})
    }

    /// An initial fetch has a different empty state from a filter with no results.
    fn projection(&self, now: i64) -> Value {
        let mut model = self.guide.view(now);
        let kind = if model.get("vod").and_then(Value::as_bool) == Some(true) {
            Kind::Vod
        } else {
            Kind::Live
        };
        let loading = json!(
            self.jobs
                .iter()
                .any(|job| job.generation == self.generation && job.kind == kind)
        );
        if let Some(fields) = model.as_object_mut() {
            let _ = fields.insert("loading".into(), loading);
        }
        model
    }

    /// Remove this viewer's source before dropping the working guide. Old jobs drain without publishing.
    /// spec: docs/specs/live-tv.spec.md#sources
    fn delete_source(&mut self) -> Value {
        for path in [self.file.with_extension("tmp"), self.file.clone()] {
            if let Err(error) = std::fs::remove_file(path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                return json!({"effect":"storage"});
            }
        }
        *self = Self {
            file: std::mem::take(&mut self.file),
            jobs: std::mem::take(&mut self.jobs),
            generation: self.generation.wrapping_add(1),
            ..Self::default()
        };
        json!({"effect":"deleted","groups":[]})
    }

    /// Never forward saved credentials to a newly supplied address or account.
    /// spec: docs/specs/live-tv.spec.md#sources
    fn edited_source(&self, data: &str) -> Option<Source> {
        let mut next = serde_json::from_str::<Source>(data).ok()?;
        if self.source.url.is_empty() {
            return None;
        }
        if next.url.is_empty() {
            next.url.clone_from(&self.source.url);
        }
        if next.url == self.source.url
            && (next.username.is_empty() || next.username == self.source.username)
        {
            next.username.clone_from(&self.source.username);
            if next.password.is_empty() {
                next.password.clone_from(&self.source.password);
            }
        } else if !self.source.username.is_empty() && next.username.is_empty() {
            return None;
        }
        if next.epg.is_empty() {
            next.epg.clone_from(&self.source.epg);
        }
        Some(next)
    }

    /// Search the current lineup without disturbing the guide selection.
    /// spec: docs/specs/live-tv.spec.md#guide
    fn stations(&self, term: &str) -> Value {
        let query = term.trim().to_lowercase();
        if query.is_empty() {
            return json!({"stations":[]});
        }
        let mut matches: Vec<_> = self
            .guide
            .live
            .iter()
            .filter_map(|channel| {
                let name = channel.name.to_lowercase();
                let first = name.find(&query)?;
                Some(((name != query, first), channel))
            })
            .collect();
        matches.sort_by_key(|(rank, _)| *rank);
        let stations: Vec<_> = matches.into_iter().take(MAX_STATION_MATCHES).map(|(_, channel)| {
            json!({"id":channel.id,"title":channel.name,"image":channel.logo,"region":channel.region,"category":channel.category})
        }).collect();
        json!({"stations":stations})
    }

    /// screen: docs/screens/tv-home.screen.md#for-you
    fn handle(&mut self, event: &str, now: i64) -> Value {
        match event {
            "source-info" => {
                let kind = if self.source.url.is_empty() {
                    "none"
                } else if self.source.username.is_empty() {
                    "m3u"
                } else {
                    "xtream"
                };
                return json!({"source":kind,"guide":!self.source.epg.is_empty()});
            }
            "source-delete" => return self.delete_source(),
            "source-cancel" => {
                if self.candidate.take().is_some() {
                    self.generation = self.generation.wrapping_add(1);
                }
                return Value::Null;
            }
            _ => {}
        }
        if let Some((action @ ("lookup" | "matches"), query)) = event.split_once(':') {
            if self.guide.live.is_empty() && !self.source.url.is_empty() {
                let pending = if action == "lookup" {
                    self.load(Kind::Live, now)
                } else {
                    self.jobs
                        .iter()
                        .any(|job| job.generation == self.generation && job.kind == Kind::Live)
                };
                return json!({"pending":pending,"failed":!pending});
            }
            return self.stations(query);
        }
        if event == "home" {
            if !self.guide.prefs.has_members() {
                return json!({"groups":[]});
            }
            if !self.source.url.is_empty()
                && (self.guide.live.is_empty() || now.saturating_sub(self.last_refresh) >= 3600)
            {
                self.home_pending = self.load(Kind::Live, now);
            }
            return json!({"groups":self.guide.home_groups()});
        }
        if let Some(data) = event.strip_prefix("station:") {
            let Ok((group, id)) = serde_json::from_str::<(String, String)>(data) else {
                return json!({"effect":"failed"});
            };
            let Some(index) = self.guide.home_station(&group, &id) else {
                return json!({"effect":"failed"});
            };
            return self
                .tune(&format!("live:{index}:0"), now)
                .unwrap_or_else(|| json!({"effect":"failed"}));
        }
        let mut reply = self.guide_event(event, now);
        if self.home_pending
            && !self
                .jobs
                .iter()
                .any(|job| job.generation == self.generation && job.kind == Kind::Live)
            && let Some(fields) = reply.as_object_mut()
        {
            self.home_pending = false;
            let _ = fields.insert("groups".into(), json!(self.guide.home_groups()));
        }
        reply
    }

    fn begin_source(&mut self, action: &str, data: &str) -> bool {
        let candidate = if action == "source" {
            serde_json::from_str::<Source>(data).ok()
        } else {
            self.edited_source(data)
        };
        let Some(mut source) = candidate else {
            return false;
        };
        if action == "clear-guide" {
            source.epg.clear();
        }
        if source.url.is_empty() || source.username.is_empty() != source.password.is_empty() {
            return false;
        }
        self.candidate = Some(source);
        self.generation = self.generation.wrapping_add(1);
        true
    }

    /// Run guide input, playback notifications and background completions.
    fn guide_event(&mut self, event: &str, now: i64) -> Value {
        let mut effect = String::new();
        if let Some((action @ ("source" | "edit-source" | "clear-guide"), data)) =
            event.split_once(':')
        {
            if !self.begin_source(action, data) {
                return json!({"effect":"invalid"});
            }
            effect = "refresh".into();
        } else if event == "tick" {
            let completion = self.receive(now);
            if completion.is_none()
                && let Some(reminder) = self.due(now)
            {
                return json!({"effect":"reminder","reminder":reminder});
            }
            if let Some(result) = completion {
                effect = result;
            } else if now % 15 != 0 {
                return Value::Null;
            }
        } else if event == "accept" || event == "dismiss" {
            let Some(r) = self.pending.take() else {
                return Value::Null;
            };
            let _ = self.save();
            if event == "dismiss" || r.end <= now {
                return Value::Null;
            }
            let Some(i) = self.guide.live.iter().position(|c| c.id == r.id) else {
                return json!({"effect":"failed"});
            };
            effect = format!("tune:live:{i}:0");
        } else if matches!(event, "failed-playback" | "stop") {
            if event == "stop" {
                self.retry_station.clear();
                self.guide.playing.clear();
            } else if !self.guide.playing.is_empty() {
                self.retry_station = std::mem::take(&mut self.guide.playing);
            }
            return Value::Null;
        } else if event == "retry-vod" {
            effect = "vod".into();
        } else if event == "profile" {
            if self.guide.prefs.reminders.is_empty() {
                return Value::Null;
            }
            effect = "refresh".into();
        } else {
            if event == "open" && self.source.url.is_empty() {
                return json!({"effect":"initial"});
            }
            if event == "ready" && !self.retry_station.is_empty() {
                self.guide.playing = std::mem::take(&mut self.retry_station);
            }
            effect = self.guide.update(event, now);
            if event == "open"
                && (self.guide.live.is_empty() || now.saturating_sub(self.last_refresh) >= 3600)
            {
                effect = "refresh".into();
            }
        }
        if let Some(token) = effect.strip_prefix("tune:") {
            if event == "preview"
                && let Some(Value::Object(mut plan)) = self.tune(token, now)
            {
                let _ = plan.insert("effect".into(), json!("preview"));
                let _ = plan.insert("model".into(), self.guide.view(now));
                return Value::Object(plan);
            }
            return self
                .tune(token, now)
                .unwrap_or_else(|| json!({"effect":"failed"}));
        }
        match effect.as_str() {
            "refresh" => {
                effect = if self.load(Kind::Live, now) {
                    "loading"
                } else {
                    self.candidate = None;
                    "failed"
                }
                .into();
            }
            "vod" if self.guide.vod.is_empty() => {
                effect = if self.load(Kind::Vod, now) {
                    "loading"
                } else {
                    "failed"
                }
                .into();
            }
            "save" if !self.save() => effect = "storage".into(),
            _ => {}
        }
        json!({"effect":effect,"model":self.projection(now),"programme":self.programme(now)})
    }
}

#[cfg(target_os = "android")]
mod bridge;
#[cfg(test)]
mod tests;
