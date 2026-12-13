//! Only a requested dropdown materializes provider choices. Ready events are the
//! sole evidence for Working. Never probe, count or filter stations during render.
//! spec: docs/specs/live-tv.spec.md#filters

use super::{BTreeSet, Channel, Filter, Focus, Guide, groups::GroupIndex, menu::Menu};

/// Built-ins precede viewer-created groups.
pub(super) const COLLECTIONS: [&str; 3] = ["live", "favourites", "vod"];

/// Catalogue and guide availability are distinct from playback confirmation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Availability {
    /// Includes unknown streams.
    #[default]
    All,
    /// Streams whose player reported ready in this session.
    Working,
    /// At least one programme for this station.
    Guided,
}

/// Combined predicates retained across toolbar selections.
#[derive(Default)]
pub(super) struct Filters {
    /// Exact provider region.
    region: String,
    /// Exact provider category.
    category: String,
    /// Explicit language only.
    language: String,
    /// Optional ready or schedule constraint.
    availability: Availability,
    /// Positive playback results, local to this source and session.
    working: BTreeSet<String>,
    /// Matching rows with guide listings, recomputed with the row index.
    pub(super) guided: usize,
}

/// A stable snapshot keeps the selected choice and scroll position independent of new listings.
pub(super) struct Dropdown {
    /// Originating toolbar target.
    pub(super) tab: usize,
    /// Localized label keys with optional provider values.
    pub(super) choices: Vec<(&'static str, String)>,
    /// Active item, distinct from hover and focus.
    pub(super) selected: Option<usize>,
}

/// Current collection and provider controls in reading order.
pub(super) const TABS: [&str; 7] = [
    "live",
    "region",
    "category",
    "language",
    "availability",
    "search",
    "sources",
];

impl Filters {
    /// Apply combined exact labels without transforming strings in the scan.
    pub(super) fn accepts(&self, c: &Channel, guided: bool) -> bool {
        (self.region.is_empty() || self.region == c.region)
            && (self.category.is_empty() || self.category == c.category)
            && (self.language.is_empty() || self.language == c.language)
            && match self.availability {
                Availability::All => true,
                Availability::Working => self.working.contains(&c.id),
                Availability::Guided => guided,
            }
    }
}

impl Guide {
    /// A label key and the raw provider label, if present.
    pub(super) fn tab_label(&self, key: &'static str) -> (&'static str, &str) {
        let filters = &self.filters;
        match key {
            "live" => match self.filter {
                Filter::Live => ("live", ""),
                Filter::Favourites => ("favourites", ""),
                Filter::Vod => ("vod", ""),
                Filter::Group(i) => self
                    .prefs
                    .groups
                    .get(i.0)
                    .map_or(("live", ""), |g| ("group", g.name.as_str())),
            },
            "region" => (key, &filters.region),
            "category" => (key, &filters.category),
            "language" => (key, &filters.language),
            "availability" => (
                match filters.availability {
                    Availability::All => "availability",
                    Availability::Working => "working",
                    Availability::Guided => "with_guide",
                },
                "",
            ),
            _ => (key, ""),
        }
    }

    /// Build only the requested set, in stable provider-label order.
    pub(super) fn dropdown(&mut self, tab: usize) -> String {
        let Some(&key) = TABS.get(tab) else {
            return String::new();
        };
        if key == "search" {
            return "search".into();
        }
        let keys: &[&str] = match key {
            "live" => &COLLECTIONS,
            "availability" if self.filter != Filter::Vod => {
                &["availability", "working", "with_guide"]
            }
            "sources" => &["refresh", "setup"],
            _ => &[],
        };
        let mut choices: Vec<_> = keys.iter().map(|&k| (k, String::new())).collect();
        if key == "live" {
            choices.extend(self.prefs.groups.iter().map(|g| ("group", g.name.clone())));
            if matches!(self.filter, Filter::Group(_)) {
                choices.extend([
                    ("rename_group", String::new()),
                    ("delete_group", String::new()),
                ]);
            }
        }
        if choices.is_empty() {
            choices.push((key, String::new()));
            let labels: BTreeSet<_> = self
                .catalogue()
                .iter()
                .filter_map(|c| {
                    let label = match key {
                        "region" => &c.region,
                        "category" => &c.category,
                        "language" => &c.language,
                        _ => return None,
                    };
                    (!label.is_empty()).then_some(label.as_str())
                })
                .collect();
            choices.extend(
                labels
                    .into_iter()
                    .map(|label| ("variant", label.to_owned())),
            );
        }
        let (label, value) = self.tab_label(key);
        let selected = choices.iter().position(|(k, v)| {
            if value.is_empty() {
                label == *k
            } else {
                value == v
            }
        });
        self.revision = self.revision.wrapping_add(1);
        self.menu = Some(Menu {
            index: selected.unwrap_or_default(),
            window_anchor: selected.unwrap_or_default(),
            dropdown: Some(Dropdown {
                tab,
                choices,
                selected,
            }),
            ..Menu::default()
        });
        String::new()
    }

    /// Preserve the filter target for chaining. Down re-enters matching stations.
    pub(super) fn apply_filter(&mut self, dropdown: &Dropdown, index: usize) -> String {
        let Some((label, value)) = dropdown.choices.get(index) else {
            return String::new();
        };
        let Some(&key) = TABS.get(dropdown.tab) else {
            return String::new();
        };
        match key {
            "sources" => return (*label).into(),
            "live" => {
                self.filter = match *label {
                    "favourites" => Filter::Favourites,
                    "group" => Filter::Group(GroupIndex(index.saturating_sub(COLLECTIONS.len()))),
                    "vod" => Filter::Vod,
                    _ => Filter::Live,
                };
                if self.filter == Filter::Vod {
                    self.filters.availability = Availability::All;
                }
            }
            "region" => self.filters.region.clone_from(value),
            "category" => self.filters.category.clone_from(value),
            "language" => self.filters.language.clone_from(value),
            "availability" => {
                self.filters.availability = match *label {
                    "working" => Availability::Working,
                    "with_guide" => Availability::Guided,
                    _ => Availability::All,
                }
            }
            _ => return String::new(),
        }
        self.first();
        self.focus = Focus::Tab(dropdown.tab);
        if self.filter == Filter::Vod && self.vod.is_empty() {
            "vod".into()
        } else {
            String::new()
        }
    }

    /// Apply positive evidence once. Never infer readiness from a tune request.
    pub(super) fn ready(&mut self) {
        if !self.playing.is_empty()
            && self.filters.working.insert(self.playing.clone())
            && self.filters.availability == Availability::Working
        {
            self.refilter();
        }
    }

    /// Receiving guide data should not close a menu or reset the current time.
    pub(super) fn schedule_changed(&mut self) {
        if self.filters.availability == Availability::Guided {
            self.refilter();
        } else if self.filter != Filter::Vod {
            self.filters.guided = self
                .rows
                .iter()
                .filter_map(|&i| self.live.get(i))
                .filter(|c| !self.listings(c).is_empty())
                .count();
        }
    }

    /// Preserve open choices during an unrelated asynchronous completion.
    fn refilter(&mut self) {
        let menu = self.menu.take();
        let selected = self.rows.get(self.row).copied();
        self.rebuild(selected);
        if menu.as_ref().is_some_and(|m| m.dropdown.is_some())
            || selected == self.rows.get(self.row).copied()
        {
            self.menu = menu;
        }
    }
}

impl Filters {
    #[cfg(any(test, target_os = "android"))]
    /// A Home shortcut bypasses temporary filters while retaining playback evidence.
    /// screen: docs/screens/tv-home.screen.md#for-you
    pub(super) fn clear_selection(&mut self) {
        self.region.clear();
        self.category.clear();
        self.language.clear();
        self.availability = Availability::All;
    }
}
