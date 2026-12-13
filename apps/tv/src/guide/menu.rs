//! Finite programme commands and the virtualized variant submenu.
//! screen: docs/screens/live-tv.screen.md#behaviours

use super::{Filter, Focus, Guide, Layout, Reminder};

/// An options dialog keeps the original reminder target while the clock advances.
#[derive(Default)]
pub(super) struct Menu {
    /// Selected option in the complete list.
    pub(super) index: usize,
    /// Last remote target. Hover must never scroll an option away from the pointer.
    pub(super) window_anchor: usize,
    /// Toolbar choices, independent of any selected station.
    pub(super) dropdown: Option<super::filters::Dropdown>,
    /// Switch to stream selection.
    pub(super) variants: bool,
    /// Only a future programme offers notification.
    pub(super) reminder: Option<Reminder>,
}

/// Keep every control visible on the 720p baseline.
const MENU_ROWS: usize = 6;

impl Guide {
    /// Use the same (station, start) key for the marker, removal and insertion.
    pub(super) fn scheduled(&self, id: &str, start: i64) -> bool {
        self.prefs
            .reminders
            .iter()
            .any(|r| r.id == id && r.start == start)
    }

    /// Present at most one instance of each action.
    fn options(&self) -> impl Iterator<Item = &'static str> {
        let channel = self.channel(self.row);
        let saved = channel.is_some_and(|c| self.prefs.favourites.contains(&c.id));
        let pinned = channel.is_some_and(|c| self.prefs.pinned.as_ref() == Some(&c.id));
        let notify = self
            .menu
            .as_ref()
            .and_then(|m| m.reminder.as_ref())
            .map(|r| {
                if self.scheduled(&r.id, r.start) {
                    "cancel_notify"
                } else {
                    "notify"
                }
            });
        [
            notify,
            Some("watch"),
            Some(if saved { "unfavourite" } else { "favourite" }),
            Some(if pinned { "unpin" } else { "pin" }),
            channel.filter(|c| c.variants.len() > 1).map(|_| "variants"),
            Some("cancel"),
        ]
        .into_iter()
        .flatten()
    }

    /// Count without walking a provider's variant list.
    pub(super) fn option_count(&self) -> usize {
        if let Some(dropdown) = self.menu.as_ref().and_then(|m| m.dropdown.as_ref()) {
            dropdown.choices.len()
        } else if self.menu.as_ref().is_some_and(|m| m.variants) {
            self.channel(self.row).map_or(0, |c| c.variants.len())
        } else {
            self.options().count()
        }
    }

    /// Current page, keeping the selected variant in view.
    pub(super) fn option_range(&self) -> std::ops::Range<usize> {
        let count = self.option_count();
        let index = self.menu.as_ref().map_or(0, |m| m.window_anchor);
        let first = index
            .saturating_sub(MENU_ROWS / 2)
            .min(count.saturating_sub(MENU_ROWS));
        first..first.saturating_add(MENU_ROWS).min(count)
    }

    /// A label key and optional provider text.
    pub(super) fn option(&self, index: usize) -> Option<(&'static str, &str)> {
        if let Some(dropdown) = &self.menu.as_ref()?.dropdown {
            let (key, value) = dropdown.choices.get(index)?;
            Some((*key, value))
        } else if self.menu.as_ref()?.variants {
            Some((
                "variant",
                self.channel(self.row)?.variants.get(index)?.name.as_str(),
            ))
        } else {
            Some((self.options().nth(index)?, ""))
        }
    }

    /// Resolve only catalogue indices at this boundary. Keep private URLs out of UI messages.
    pub(super) fn tune(&self, variant: usize) -> String {
        let Some(index) = self.rows.get(self.row) else {
            return String::new();
        };
        if self
            .channel(self.row)
            .is_none_or(|c| variant >= c.variants.len())
        {
            return String::new();
        }
        let source = if self.filter == Filter::Vod {
            "vod"
        } else {
            "live"
        };
        format!("tune:{source}:{index}:{variant}")
    }

    /// Commit one focused action, never a hovered sibling.
    pub(super) fn activate(&mut self, now: i64) -> String {
        if let Some(menu) = &self.menu {
            let index = menu.index;
            return self.choose(index, now);
        }
        if let Focus::Tab(tab) = self.focus {
            return self.dropdown(tab);
        }
        let Some(channel) = self.channel(self.row) else {
            return String::new();
        };
        let reminder = self
            .selected(now)
            .filter(|p| p.start > now && self.focus == Focus::Programme)
            .map(|p| Reminder {
                id: channel.id.clone(),
                channel: channel.name.clone(),
                title: p.title.clone(),
                start: p.start,
                end: p.end,
            });
        if reminder.is_some()
            || (self.focus == Focus::Station
                && self.layout != Layout::Simple
                && self.filter != Filter::Vod)
        {
            self.revision = self.revision.wrapping_add(1);
            self.menu = Some(Menu {
                reminder,
                ..Menu::default()
            });
            String::new()
        } else {
            self.tune(0)
        }
    }

    /// Save a preference, descend into the variant list, or tune immediately.
    fn choose(&mut self, index: usize, now: i64) -> String {
        let Some((label, _)) = self.option(index) else {
            return String::new();
        };
        let Some(mut menu) = self.menu.take() else {
            return String::new();
        };
        self.revision = self.revision.wrapping_add(1);
        if let Some(dropdown) = &menu.dropdown {
            return self.apply_filter(dropdown, index);
        }
        let Some(channel) = self.channel(self.row) else {
            return String::new();
        };
        match label {
            "watch" | "variant" => return self.tune(if menu.variants { index } else { 0 }),
            "variants" => {
                menu.variants = true;
                menu.index = 0;
                menu.window_anchor = 0;
                self.menu = Some(menu);
                return String::new();
            }
            "notify" | "cancel_notify" => {
                let Some(reminder) = menu.reminder else {
                    return String::new();
                };
                self.prefs
                    .reminders
                    .retain(|r| r.id != reminder.id || r.start != reminder.start);
                if label == "notify" && reminder.start > now {
                    self.prefs.reminders.push(reminder);
                }
                return "save".into();
            }
            "pin" => self.prefs.pinned = Some(channel.id.clone()),
            "unpin" => self.prefs.pinned = None,
            "favourite" | "unfavourite" => {
                let id = channel.id.clone();
                if !self.prefs.favourites.remove(&id) {
                    let _ = self.prefs.favourites.insert(id); // Known absent.
                }
            }
            _ => return String::new(),
        }
        self.rebuild(self.rows.get(self.row).copied());
        "save".into()
    }
}
