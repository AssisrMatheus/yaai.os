//! Theme-owned routes and the single input boundary of the window.
//! screen: docs/screens/sample-library.screen.md

use crate::launch::Launch;
use ui_primitives::{
    Controlled, Direction, Edge, Input, Listbox, ListboxMsg, ListboxState, Orientation, Position,
    ReadingDirection, RovingFocusOptions, listbox,
};
use vision_components::{Mode, Route, RouteMsg};
use yaai_sample_library::{Effect, Key, Model, Msg, Region};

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
    /// Change the active theme's mode.
    Mode,
}

impl MenuItem {
    /// Compact focus order for the available category and mode.
    fn enabled(category: bool) -> &'static [Self] {
        if category {
            &[Self::Category, Self::Mode]
        } else {
            &[Self::Mode]
        }
    }
}

/// State retained when changing mode or temporarily leaving a screen.
pub(super) struct Host {
    /// Screen instance, kept alive while hidden.
    pub(super) screen: Model,
    /// Active theme’s current location.
    pub(super) route: Route,
    /// Active panel material.
    pub(super) mode: Mode,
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

/// Initialise focus through the listbox without retaining selection on a repeatable action.
fn menu_at(count: usize, focus: Option<Position>) -> (Listbox, ListboxState) {
    let menu = listbox(
        count,
        Controlled::Value(focus),
        RovingFocusOptions {
            orientation: Orientation::Horizontal,
            reading: ReadingDirection::LeftToRight,
            edge: Edge::Yield,
        },
    );
    (menu.api, menu.state.restore_selection(None))
}

impl Host {
    /// Initialise the theme menu and retained screen.
    pub(super) fn new(launch: Launch, screen: Model, available: bool) -> Self {
        let menu_items = MenuItem::enabled(available);
        let (navigation, menu) = menu_at(menu_items.len(), None);
        Self {
            screen,
            route: Route::entry(available),
            mode: Mode::Glass,
            gallery: launch.gallery,
            menu_items,
            case: 0,
            available,
            navigation,
            menu,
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
                if self.menu_items.get(position.0).is_some() {
                    self.menu = menu_at(self.menu_items.len(), Some(position)).1;
                    self.menu_input(Input::Press(position));
                }
                return None;
            }
            Event::Remote(key) if self.gallery => {
                match key {
                    Key::Back => self.gallery = false,
                    Key::Up | Key::Left => self.case = self.case.saturating_sub(1),
                    Key::Down | Key::Right => self.case = self.case.saturating_add(1),
                    Key::Ok => self.mode = self.mode.toggled(),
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
                self.route = self.route.update(RouteMsg::Return, self.available);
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
                Some(MenuItem::Category) => {
                    self.route = self.route.update(RouteMsg::Open, self.available);
                }
                Some(MenuItem::Mode) => self.mode = self.mode.toggled(),
                None => {}
            },
        }
    }
}

#[cfg(test)]
mod bundled_theme_tests {
    use super::{Event, Host, Launch, MenuItem, Mode, Model, Position};
    use std::num::NonZeroUsize;
    use yaai_sample_library::Language;

    /// No inactive category or alternate theme can retain focus.
    #[test]
    fn mode_is_available_with_or_without_the_category() {
        for available in [false, true] {
            let mut host = Host::new(
                Launch::default(),
                Model::new(16, NonZeroUsize::MIN, Language::English),
                available,
            );
            let index = usize::from(available);
            assert_eq!(host.menu_items().len(), index + 1);
            assert_eq!(host.menu_items().get(index), Some(&MenuItem::Mode));
            let _ = host.update(Event::Menu(Position(index)));
            assert_eq!(host.mode, Mode::Opaque);
            assert_eq!(host.route.collection(), available);
        }
    }
}
