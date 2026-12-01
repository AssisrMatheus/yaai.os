//! Theme-owned routes and the single input boundary of the window.
//! screen: docs/screens/sample-library.screen.md

use crate::launch::{Launch, Theme};
use hearth_components as hearth;
use orbit_components as orbit;
use ui_primitives::{
    Controlled, Direction, Edge, Input, Listbox, ListboxMsg, ListboxState, Orientation, Position,
    ReadingDirection, RovingFocusOptions, listbox,
};
use yaai_sample_library::{Effect, Key, Model, Msg, Region};

/// Theme route carrying its private navigation state.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    /// Hearth home or library.
    Hearth(hearth::Route),
    /// Orbit rail or library.
    Orbit(orbit::Route),
}

impl Route {
    /// Resolve the theme entry using the registered contribution.
    fn entry(theme: Theme, available: bool) -> Self {
        match theme {
            Theme::Hearth => Self::Hearth(hearth::Route::entry(available)),
            Theme::Orbit => Self::Orbit(orbit::Route::entry(available)),
        }
    }
    /// Which theme owns this location.
    pub(super) fn theme(self) -> Theme {
        match self {
            Self::Hearth(_) => Theme::Hearth,
            Self::Orbit(_) => Theme::Orbit,
        }
    }
    /// Whether the active theme hosts the library at this location.
    pub(super) fn collection(self) -> bool {
        matches!(
            self,
            Self::Hearth(hearth::Route::Collection) | Self::Orbit(orbit::Route::Collection)
        )
    }
    /// Delegate entry and return to the owning theme.
    fn navigate(self, open: bool, available: bool) -> Self {
        match self {
            Self::Hearth(route) => Self::Hearth(route.update(
                if open {
                    hearth::RouteMsg::Open
                } else {
                    hearth::RouteMsg::Return
                },
                available,
            )),
            Self::Orbit(route) => Self::Orbit(route.update(
                if open {
                    orbit::RouteMsg::Open
                } else {
                    orbit::RouteMsg::Return
                },
                available,
            )),
        }
    }
}

/// Message consumed by the host update.
#[derive(Clone, Copy)]
pub(super) enum Event {
    /// Six-button navigation from the platform.
    Remote(Key),
    /// Addressed update for the library, including hidden completions.
    Screen(Msg),
    /// Activate one of the category/settings stops.
    Menu(Position),
    /// Activate the visible screen action.
    Action(Region),
}

/// Descriptors interpreted by the GPUI host.
#[derive(Clone, Copy)]
pub(super) enum Command {
    /// Work emitted by the contribution.
    Screen(Effect),
    /// Close the outermost window.
    Close,
}

/// One enabled destination or setting in the theme menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuItem {
    /// Open the contributed library.
    Category,
    /// Activate the alternate enabled theme.
    Theme,
    /// Change the active theme's mode.
    Mode,
}

impl MenuItem {
    /// Compact focus order for the currently registered category and theme programs.
    fn enabled(category: bool, single_theme: bool) -> &'static [Self] {
        match (category, single_theme) {
            (true, false) => &[Self::Category, Self::Theme, Self::Mode],
            (true, true) => &[Self::Category, Self::Mode],
            (false, false) => &[Self::Theme, Self::Mode],
            (false, true) => &[Self::Mode],
        }
    }
}

/// State retained when changing theme or temporarily leaving a screen.
pub(super) struct Host {
    /// Screen instance, kept alive while hidden.
    pub(super) screen: Model,
    /// Active theme’s current location.
    pub(super) route: Route,
    /// Use the alternate mode in the active theme.
    pub(super) alternate: bool,
    /// Launch the component gallery.
    pub(super) gallery: bool,
    /// Gallery case currently on display.
    pub(super) case: usize,
    /// Compact list shared with rendering and focus traversal.
    menu_items: &'static [MenuItem],
    /// Registered sample category availability.
    available: bool,
    /// Shared directional movement rules for the theme menu.
    navigation: Listbox,
    /// Menu focus and selection.
    menu: ListboxState,
}

impl Host {
    /// Initialise the theme menu and retained screen.
    pub(super) fn new(launch: Launch, screen: Model, available: bool) -> Self {
        let menu_items = MenuItem::enabled(available, launch.single_theme);
        let menu = listbox(
            menu_items.len(),
            Controlled::Value(None),
            RovingFocusOptions {
                orientation: Orientation::Horizontal,
                reading: ReadingDirection::LeftToRight,
                edge: Edge::Yield,
            },
        );
        Self {
            screen,
            route: Route::entry(launch.theme, available),
            alternate: false,
            gallery: launch.gallery,
            menu_items,
            case: 0,
            available,
            navigation: menu.api,
            menu: menu.state,
        }
    }
    /// Menu items in the primitive's focus and activation order.
    pub(super) fn menu_items(&self) -> &'static [MenuItem] {
        self.menu_items
    }

    /// Currently highlighted menu stop.
    pub(super) fn stop(&self) -> Option<Position> {
        self.menu.focused()
    }

    /// Route every platform and worker message through the same update.
    pub(super) fn update(&mut self, event: Event) -> Option<Command> {
        let message = match event {
            Event::Screen(message) => message,
            Event::Action(region) => {
                let _ = self.screen.update(Msg::Focus(region));
                Msg::Remote(Key::Ok)
            }
            Event::Menu(position) => {
                self.menu_input(Input::Press(position));
                return None;
            }
            Event::Remote(key) if self.gallery => {
                match key {
                    Key::Back => self.gallery = false,
                    Key::Up | Key::Left => self.case = self.case.saturating_sub(1),
                    Key::Down | Key::Right => self.case = self.case.saturating_add(1),
                    Key::Ok => self.alternate = !self.alternate,
                }
                return None;
            }
            Event::Remote(key) if self.route.collection() => Msg::Remote(key),
            Event::Remote(key) => {
                self.menu_input(match key {
                    Key::Back => return Some(Command::Close),
                    Key::Left | Key::Up => Input::Move(Direction::Left),
                    Key::Right | Key::Down => Input::Move(Direction::Right),
                    Key::Ok => Input::Ok,
                });
                return None;
            }
        };
        match self.screen.update(message)? {
            Effect::Return => {
                self.route = self.route.navigate(false, self.available);
                None
            }
            Effect::SetLanguage(_) => None,
            command @ (Effect::Save { .. } | Effect::Cancel { .. }) => {
                Some(Command::Screen(command))
            }
        }
    }

    /// Accept the shared primitive's movement or activation proposal.
    fn menu_input(&mut self, input: Input) {
        let Some(message) = self.navigation.input(self.menu, input) else {
            return;
        };
        match message {
            ListboxMsg::Focus(_) => self.menu = self.menu.update(message),
            ListboxMsg::Select(change) => match self.menu_items().get(change.value.0) {
                Some(MenuItem::Category) => self.route = self.route.navigate(true, self.available),
                Some(MenuItem::Theme) => {
                    self.route = Route::entry(
                        match self.route.theme() {
                            Theme::Hearth => Theme::Orbit,
                            Theme::Orbit => Theme::Hearth,
                        },
                        self.available,
                    );
                }
                Some(MenuItem::Mode) => self.alternate = !self.alternate,
                None => {}
            },
        }
    }
}

#[cfg(test)]
mod bundled_theme_tests {
    use super::{Event, Host, Launch, MenuItem, Model, Position, Theme};
    use std::num::NonZeroUsize;
    use yaai_sample_library::Language;

    /// A sole enabled theme offers only its current mode at the second menu stop.
    #[test]
    fn a_disabled_alternate_has_no_focus_or_activation_target() {
        let start = Launch::bundled("orbit", false, false).unwrap();
        let mut host = Host::new(
            start,
            Model::new(16, NonZeroUsize::MIN, Language::English),
            true,
        );
        assert_eq!(host.menu_items(), &[MenuItem::Category, MenuItem::Mode]);
        let _ = host.update(Event::Menu(Position(1)));
        assert!(host.route.theme() == Theme::Orbit && host.alternate);
    }
}
