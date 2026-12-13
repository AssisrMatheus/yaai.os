//! Live TV guide and profile choices. The host supplies epoch seconds, sorted schedules
//! and a loaded event after replacing a catalogue. Refilter on the serialized worker,
//! never on the renderer. Navigation reads indexed rows and searches one schedule.
//! spec: docs/specs/live-tv.spec.md#guide

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ui_behaviours::roving_focus::{
    Direction, Edge, Orientation, ReadingDirection, RovingFocusOptions, bind_roving_focus,
};
use ui_kernel::Position;

use crate::iptv::{Channel, Programme, Schedule};

use filters::{Filters, TABS};
mod filters;
mod groups;
mod menu;
#[cfg(test)]
mod tests;
mod view;

/// Programme identity and reminder copy survive a guide refresh without credentials.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Reminder {
    /// Stable station key.
    pub id: String,
    /// Station name at selection.
    pub channel: String,
    /// Programme name at selection.
    pub title: String,
    /// Inclusive start, Unix seconds.
    pub start: i64,
    /// Exclusive expiry, Unix seconds.
    pub end: i64,
}

/// Choices stored with one profile and source.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Prefs {
    /// Promoted station, independent of favourites.
    pub pinned: Option<String>,
    /// Saved live stations.
    pub favourites: BTreeSet<String>,
    /// Viewer-created collections in creation order.
    groups: Vec<groups::Group>,
    /// Pending notifications.
    pub reminders: Vec<Reminder>,
}

/// Station collection to index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Filter {
    /// All linear streams.
    #[default]
    Live,
    /// Only saved linear streams.
    Favourites,
    /// A viewer-created collection.
    Group(groups::GroupIndex),
    /// Individually playable on-demand titles.
    Vod,
}

/// Remember grid focus while a modal temporarily owns input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Focus {
    /// Toolbar action or collection.
    Tab(usize),
    /// Station options.
    Station,
    /// Listing at the selected time.
    #[default]
    Programme,
}

/// Pure guide model. Stream locations never enter the rendered projection.
#[derive(Default)]
pub struct Guide {
    /// Provider order, one row per group of variants.
    pub live: Arc<Vec<Channel>>,
    /// On-demand titles, loaded separately.
    pub vod: Arc<Vec<Channel>>,
    /// Sorted, non-overlapping programme intervals by station key.
    pub schedule: Arc<Schedule>,
    /// Profile-owned selections.
    pub prefs: Prefs,
    /// Actual tuned station. Moving focus never changes playback.
    pub playing: String,
    /// Selected collection.
    filter: Filter,
    /// Provider selections and availability evidence for this session.
    filters: Filters,
    /// Search text as entered.
    query: String,
    /// Indirection into the selected catalogue, including pin order.
    rows: Vec<usize>,
    /// Keep the source of those indices until replacement so a refresh can restore focus by id.
    indexed: Arc<Vec<Channel>>,
    /// Reject pointer callbacks from a previous row ordering or modal.
    revision: u64,
    /// Selected row in filtered order.
    row: usize,
    /// First visible row. Hover never scrolls the list.
    top: usize,
    /// Wall-clock anchor retained when moving vertically. Zero follows live time.
    anchor: i64,
    /// Input target behind any open modal.
    focus: Focus,
    /// Open options or variant picker.
    menu: Option<menu::Menu>,
    /// Active reading layout.
    layout: Layout,
    /// Continue past the feature into the seven-row guide.
    expanded: bool,
}

/// Mutually exclusive entry points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Layout {
    /// Full guide and toolbar.
    #[default]
    Full,
    /// Lower third guide.
    Compact,
    /// Station and listing columns beside playback.
    Simple,
}

impl std::fmt::Debug for Guide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Guide")
            .field("filter", &self.filter)
            .field("rows", &self.rows.len())
            .field("focus", &self.focus)
            .finish_non_exhaustive()
    }
}

/// Use the same edge behaviour as the Home bar.
fn step(index: usize, count: usize, direction: Direction, orientation: Orientation) -> usize {
    let options = RovingFocusOptions {
        orientation,
        reading: ReadingDirection::LeftToRight,
        edge: Edge::Yield,
    };
    bind_roving_focus(options, count, Some(Position(index)), direction)
        .map_or(index, |change| change.value.0)
}

/// First listing still on or yet to come at the given instant.
fn remaining(listings: &[Programme], time: i64) -> &[Programme] {
    listings
        .split_at(listings.partition_point(|show| show.end <= time))
        .1
}

impl Guide {
    /// Apply a host message. Return an empty string for local changes or a single
    /// command token for the host. Unknown and stale pointer targets are inert.
    #[must_use]
    pub fn update(&mut self, event: &str, now: i64) -> String {
        if let Some(effect) = self.group_dialog(event) {
            return effect;
        }
        match event {
            "open" | "compact" | "simple" => {
                self.expanded = false;
                self.layout = match event {
                    "compact" => Layout::Compact,
                    "simple" => Layout::Simple,
                    _ => Layout::Full,
                };
                self.anchor = 0;
                self.focus = if self.layout == Layout::Simple {
                    Focus::Station
                } else {
                    Focus::Programme
                };
                let reset = self.layout != Layout::Full
                    && (matches!(self.filter, Filter::Vod | Filter::Favourites)
                        || !self.query.is_empty());
                if reset {
                    if !matches!(self.filter, Filter::Group(_)) {
                        self.filter = Filter::Live;
                    }
                    self.query.clear();
                }
                let catalogue = if self.filter == Filter::Vod {
                    &self.vod
                } else {
                    &self.live
                };
                if reset || self.rows.is_empty() || !Arc::ptr_eq(&self.indexed, catalogue) {
                    self.rebuild(None);
                } else {
                    self.menu = None;
                    self.revision = self.revision.wrapping_add(1);
                    self.reveal();
                }
                if !self.playing.is_empty()
                    && self.channel(self.row).is_none_or(|c| c.id != self.playing)
                    && let Some(row) = self.rows.iter().position(|&i| {
                        self.catalogue()
                            .get(i)
                            .is_some_and(|c| c.id == self.playing)
                    })
                {
                    self.row = row;
                    self.reveal();
                }
            }
            "preview"
                if self.layout == Layout::Full
                    && self.filter != Filter::Vod
                    && self.menu.is_none()
                    && self.playing.is_empty() =>
            {
                return self.tune(0);
            }
            "loaded" => self.loaded(),
            "ready" => self.ready(),
            "schedule" => self.schedule_changed(),
            "back" => return self.back(),
            "ok" => return self.activate(now),
            "up" if self.menu.is_none()
                && matches!(self.focus, Focus::Tab(_))
                && self.layout == Layout::Full =>
            {
                return "navbar".into();
            }
            "up" => self.navigate(Direction::Up, now),
            "down" => self.navigate(Direction::Down, now),
            "left" => self.navigate(Direction::Left, now),
            "right" => {
                if let Some(effect) = self.rename_highlighted() {
                    return effect;
                }
                self.navigate(Direction::Right, now);
            }
            _ => {
                if let Some(query) = event.strip_prefix("query:")
                    && self.menu.is_none()
                {
                    query.trim().clone_into(&mut self.query);
                    self.first();
                } else if let Some(token) = event.strip_prefix("hover:") {
                    let _ = self.point(token, now); // Hover has no activation effect.
                } else if let Some(token) = event.strip_prefix("click:")
                    && self.point(token, now)
                {
                    return self.activate(now);
                }
            }
        }
        String::new()
    }

    /// Snapshot reused for filtering and tuning.
    fn catalogue(&self) -> &[Channel] {
        if self.filter == Filter::Vod {
            &self.vod
        } else {
            &self.live
        }
    }

    /// Resolve a visible index without assuming the previous catalogue is still present.
    fn channel(&self, row: usize) -> Option<&Channel> {
        self.catalogue().get(*self.rows.get(row)?)
    }

    /// VOD never inherits a schedule, even for matching station names.
    fn listings(&self, channel: &Channel) -> &[Programme] {
        if self.filter == Filter::Vod {
            return &[];
        }
        self.schedule.get(&channel.id).map_or(&[], Vec::as_slice)
    }

    /// Resolve the common time anchor against one station, respecting guide gaps.
    fn selected(&self, now: i64) -> Option<&Programme> {
        let time = self.anchor.max(now);
        remaining(self.listings(self.channel(self.row)?), time)
            .first()
            .filter(|p| p.start <= time)
    }

    /// Rows visible at once on the television.
    fn capacity(&self) -> usize {
        match self.layout {
            Layout::Full if self.expanded => 7,
            Layout::Full | Layout::Compact => 3,
            Layout::Simple => 8,
        }
    }

    /// Move as little as possible to reveal focus.
    fn reveal(&mut self) {
        self.top = self
            .top
            .min(self.rows.len().saturating_sub(self.capacity()))
            .min(self.row)
            .max(self.row.saturating_add(1).saturating_sub(self.capacity()));
    }

    /// Return to live time at the top of the new collection.
    fn first(&mut self) {
        self.row = 0;
        self.anchor = 0;
        self.focus = Focus::Programme;
        self.rebuild(None);
    }

    /// Background VOD completion must not dismiss a live menu or reset the selected station.
    fn loaded(&mut self) {
        let channels = if self.filter == Filter::Vod {
            &self.vod
        } else {
            &self.live
        };
        if Arc::ptr_eq(channels, &self.indexed) {
            return;
        }
        let keep = self
            .rows
            .get(self.row)
            .and_then(|&i| self.indexed.get(i))
            .and_then(|old| channels.iter().position(|c| c.id == old.id));
        let enter = self.rows.is_empty() && self.focus == Focus::Tab(0);
        self.rebuild(keep);
        if enter && !self.rows.is_empty() {
            self.focus = Focus::Programme;
        }
    }

    /// Reuse index storage across scans. Keep the acted-on item selected after reordering.
    fn rebuild(&mut self, keep: Option<usize>) {
        self.menu = None;
        self.revision = self.revision.wrapping_add(1);
        let query = self.query.to_lowercase();
        let vod = self.filter == Filter::Vod;
        let channels = if vod { &self.vod } else { &self.live };
        self.indexed = Arc::clone(channels);
        self.expanded = false;
        self.rows.clear();
        self.filters.guided = 0;
        let mut pin = None;
        let members = match self.filter {
            Filter::Favourites => Some(&self.prefs.favourites),
            Filter::Group(i) => self.prefs.groups.get(i.0).map(|g| &g.members),
            Filter::Live | Filter::Vod => None,
        };
        for (index, station) in channels.iter().enumerate() {
            if members.is_some_and(|keys| !keys.contains(&station.id)) {
                continue;
            }
            let guided = !vod
                && self
                    .schedule
                    .get(&station.id)
                    .is_some_and(|shows| !shows.is_empty());
            if !self.filters.accepts(station, guided) {
                continue;
            }
            if !query.is_empty()
                && !station.name.to_lowercase().contains(&query)
                && !station.group.to_lowercase().contains(&query)
            {
                continue;
            }
            if !vod && self.prefs.pinned.as_ref() == Some(&station.id) {
                pin = Some(self.rows.len());
            }
            self.filters.guided = self.filters.guided.saturating_add(usize::from(guided));
            self.rows.push(index);
        }
        if let Some(index) = pin
            && let Some(prefix) = self.rows.get_mut(..=index)
        {
            prefix.rotate_right(1);
        }
        self.row = keep
            .and_then(|index| self.rows.iter().position(|&i| i == index))
            .unwrap_or(self.row)
            .min(self.rows.len().saturating_sub(1));
        if self.layout == Layout::Full
            && self.rows.is_empty()
            && !matches!(self.focus, Focus::Tab(_))
        {
            self.focus = Focus::Tab(0);
        }
        self.reveal();
    }

    /// Dismiss exactly one layer. A future time can be reset in a single press.
    fn back(&mut self) -> String {
        if let Some(mut menu) = self.menu.take() {
            self.revision = self.revision.wrapping_add(1);
            if let Some(trigger) = menu.submenu.take() {
                menu.index = trigger.origin();
                menu.window_anchor = menu.index;
                self.menu = Some(menu);
            }
        } else if self.layout != Layout::Full {
            return "close".into();
        } else if self.anchor != 0 {
            self.anchor = 0;
        } else if !self.query.is_empty() {
            self.query.clear();
            self.first();
        } else {
            return "exit".into();
        }
        String::new()
    }

    /// Keep the selected time stable when moving between stations with different grids.
    fn navigate(&mut self, direction: Direction, now: i64) {
        if self.menu.is_some() {
            let count = self.option_count();
            if let Some(menu) = &mut self.menu {
                menu.index = step(menu.index, count, direction, Orientation::Vertical);
                menu.window_anchor = menu.index;
            }
        } else if let Focus::Tab(tab) = self.focus {
            self.focus = if direction == Direction::Down && !self.rows.is_empty() {
                Focus::Programme
            } else {
                Focus::Tab(step(tab, TABS.len(), direction, Orientation::Horizontal))
            };
        } else if self.layout == Layout::Simple && self.focus == Focus::Programme {
            match direction {
                Direction::Left => {
                    self.anchor = 0;
                    self.focus = Focus::Station;
                }
                Direction::Right => {}
                Direction::Up => self.shift(false, now),
                Direction::Down => self.shift(true, now),
            }
        } else if self.layout == Layout::Full
            && ((direction == Direction::Up && self.row == 0)
                || (direction == Direction::Left
                    && (self.focus == Focus::Station || self.filter == Filter::Vod)))
        {
            self.expanded = false;
            self.reveal();
            self.focus = Focus::Tab(0);
        } else if matches!(direction, Direction::Up | Direction::Down) {
            self.row = step(self.row, self.rows.len(), direction, Orientation::Vertical);
            if self.layout == Layout::Full {
                self.expanded = if direction == Direction::Down {
                    self.expanded || self.row >= self.top.saturating_add(3)
                } else {
                    self.expanded && self.row >= self.top.saturating_add(3)
                };
            }
            self.reveal();
        } else {
            self.expanded = false;
            self.reveal();
            if self.focus == Focus::Station {
                if direction == Direction::Right {
                    self.focus = Focus::Programme;
                }
            } else {
                self.shift(direction == Direction::Right, now);
            }
        }
    }

    /// Seek by listing boundary, even when adjacent programmes have a gap.
    fn shift(&mut self, forward: bool, now: i64) {
        if let Some(channel) = self.channel(self.row) {
            let time = self.anchor.max(now);
            let listings = self.listings(channel);
            if forward {
                if let Some(next) = listings.get(listings.partition_point(|p| p.start <= time)) {
                    self.anchor = next.start;
                }
            } else if let Some(previous) = listings
                .split_at(listings.partition_point(|p| p.end <= time))
                .0
                .last()
                .filter(|p| p.end > now)
            {
                self.anchor = if previous.start <= now {
                    0
                } else {
                    previous.start
                };
            } else if self.anchor > now {
                self.anchor = 0;
            } else if self.filter != Filter::Vod && self.layout != Layout::Simple {
                self.focus = Focus::Station;
            }
        }
    }
}
