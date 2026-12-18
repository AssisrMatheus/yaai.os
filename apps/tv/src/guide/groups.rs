//! Named groups use stable station keys in creation order. A dialog belongs to
//! its originating menu, so replacing the catalogue invalidates a pending edit.
//! spec: docs/specs/live-tv.spec.md#guide

use super::{BTreeSet, Deserialize, Filter, Focus, Guide, Serialize, menu::Menu};

/// Limit the length of labels displayed in the collection toolbar.
const NAME_LIMIT: usize = 40;

/// Index in the current profile. Only the selected group can be removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GroupIndex(pub(super) usize);

/// A viewer's title and station keys, independent of provider category labels.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct Group {
    /// Trimmed display name.
    pub(super) name: String,
    /// Original Home identifier after renaming, absent on legacy groups.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    shelf: String,
    /// Membership persists across changes in provider ordering.
    pub(super) members: BTreeSet<String>,
}

impl Group {
    /// Keep older Home orders keyed by the original group name.
    fn shelf_key(&self) -> &str {
        if self.shelf.is_empty() {
            &self.name
        } else {
            &self.shelf
        }
    }
}

/// Requests for the native text editor or confirmation alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Start a collection with the selected station.
    Create,
    /// Preserve the current collection and its members.
    Rename(GroupIndex),
    /// Remove the selected collection after confirmation.
    Delete(GroupIndex),
}

impl Action {
    /// Command keys shared with the native dialog.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Create => "create_group",
            Self::Rename(_) => "rename_group",
            Self::Delete(_) => "delete_group",
        }
    }
}

/// Keep draft and callback identity across validation errors and schedule updates.
pub(super) struct Dialog {
    /// The only operation this reply may perform.
    pub(super) action: Action,
    /// Original menu revision, independent of later background updates.
    pub(super) token: String,
    /// Initial name or latest invalid submission.
    pub(super) name: String,
}

impl Guide {
    /// Activate a group editor without losing its parent menu or return focus.
    pub(super) fn edit_group(&mut self, mut menu: Menu, action: Action) -> String {
        let name = match action {
            Action::Create => String::new(),
            Action::Rename(i) | Action::Delete(i) => {
                let Some(group) = self.prefs.groups.get(i.0) else {
                    return String::new();
                };
                group.name.clone()
            }
        };
        menu.dialog = Some(Dialog {
            action,
            token: self.revision.to_string(),
            name,
        });
        self.menu = Some(menu);
        action.key().into()
    }

    /// Toggle in place for multi-selection. Removing from the viewed group
    /// changes the projected station, so dismiss its menu before rebuilding.
    pub(super) fn toggle_group(&mut self, menu: Menu, index: GroupIndex) -> String {
        let Some(station) = self.rows.get(self.row).and_then(|&i| self.live.get(i)) else {
            return String::new();
        };
        let Some(group) = self.prefs.groups.get_mut(index.0) else {
            return String::new();
        };
        if !group.members.remove(&station.id) {
            let _ = group.members.insert(station.id.clone()); // Known absent.
        }
        if self.filter == Filter::Group(index) {
            self.rebuild(None);
        } else {
            self.menu = Some(menu);
        }
        "save".into()
    }

    /// Keep menu input behind the dialog blocked, allowing catalogue and layout changes.
    pub(super) fn group_dialog(&mut self, event: &str) -> Option<String> {
        let menu = self.menu.as_mut().filter(|m| m.dialog.is_some())?;
        match event {
            "loaded" | "schedule" | "ready" | "open" | "compact" | "simple" => None,
            "back" | "group_cancel" => {
                menu.dialog = None;
                self.revision = self.revision.wrapping_add(1);
                Some(String::new())
            }
            _ => Some(
                event
                    .strip_prefix("group:")
                    .map_or_else(String::new, |reply| self.submit_group(reply)),
            ),
        }
    }

    /// Preserve colons in names and refuse replies from a previous dialog.
    fn submit_group(&mut self, reply: &str) -> String {
        let Some((token, raw)) = reply.split_once(':') else {
            return String::new();
        };
        let Some(dialog) = self.menu.as_mut().and_then(|m| m.dialog.as_mut()) else {
            return String::new();
        };
        if dialog.token != token {
            return String::new();
        }
        let action = dialog.action;
        let name = raw.trim();
        if !matches!(action, Action::Delete(_)) {
            let folded = name.to_lowercase();
            if name.is_empty()
                || name.chars().count() > NAME_LIMIT
                || name.contains(char::is_control)
                || self.prefs.groups.iter().enumerate().any(|(i, g)| {
                    action != Action::Rename(GroupIndex(i)) && g.name.to_lowercase() == folded
                })
            {
                raw.clone_into(&mut dialog.name);
                return "group_invalid".into();
            }
        }
        match action {
            Action::Create => {
                let Some(channel) = self.channel(self.row) else {
                    return String::new();
                };
                // Reusing a former display name must not merge two Home rows.
                let mut identifier = name.to_owned();
                while self
                    .prefs
                    .groups
                    .iter()
                    .any(|group| group.shelf_key() == identifier)
                {
                    identifier.push('#');
                }
                let group = Group {
                    shelf: identifier,
                    name: name.into(),
                    members: BTreeSet::from([channel.id.clone()]),
                };
                self.prefs.groups.push(group);
                if let Some(menu) = &mut self.menu {
                    menu.dialog = None;
                    menu.index = self.prefs.groups.len();
                    menu.window_anchor = menu.index;
                }
            }
            Action::Rename(i) => {
                let Some(group) = self.prefs.groups.get_mut(i.0) else {
                    return String::new();
                };
                if group.shelf.is_empty() {
                    group.shelf.clone_from(&group.name);
                }
                name.clone_into(&mut group.name);
                self.menu = None;
            }
            Action::Delete(i) => {
                if raw != "confirm" || i.0 >= self.prefs.groups.len() {
                    return String::new();
                }
                let _ = self.prefs.groups.remove(i.0); // Only this collection is discarded.
                self.filter = Filter::Live;
                self.focus = Focus::Tab(0);
                self.rebuild(self.rows.get(self.row).copied());
            }
        }
        self.revision = self.revision.wrapping_add(1);
        "save".into()
    }
}

impl Guide {
    #[cfg(any(test, target_os = "android"))]
    /// Project only saved memberships, independent of the guide's temporary filters.
    /// screen: docs/screens/tv-home.screen.md#for-you
    pub(crate) fn home_groups(&self) -> Vec<serde_json::Value> {
        self.prefs
            .groups
            .iter()
            .filter_map(|group| {
                let stations: Vec<_> = self
                    .live
                    .iter()
                    .filter(|station| group.members.contains(&station.id))
                    .map(|station| {
                        serde_json::json!({
                            "id": station.id, "title": station.name, "image": station.logo
                        })
                    })
                    .collect();
                (!stations.is_empty())
                    .then(|| serde_json::json!({"name": group.name, "shelf": group.shelf_key(), "stations": stations}))
            })
            .collect()
    }

    #[cfg(any(test, target_os = "android"))]
    /// Revalidate both the named group and stable station key after a lineup refresh.
    /// screen: docs/screens/tv-home.screen.md#for-you
    pub(crate) fn home_station(&mut self, name: &str, id: &str) -> Option<usize> {
        let filter = if name.is_empty() {
            Filter::Live
        } else {
            let group = self
                .prefs
                .groups
                .iter()
                .position(|g| g.name == name && g.members.contains(id))?;
            Filter::Group(GroupIndex(group))
        };
        let index = self.live.iter().position(|station| station.id == id)?;
        self.filter = filter;
        self.query.clear();
        self.filters.clear_selection();
        self.rebuild(Some(index));
        Some(index)
    }
}

#[cfg(any(test, target_os = "android"))]
impl super::Prefs {
    /// Avoid loading a provider on Home for viewers with no saved stations.
    pub(crate) fn has_members(&self) -> bool {
        self.groups.iter().any(|group| !group.members.is_empty())
    }
}
