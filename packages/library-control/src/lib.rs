//! Remote input and listbox composition for the library contribution.
//! screen: docs/screens/sample-library.screen.md
#![no_std]

use ui_primitives::{
    Controlled, Direction, Edge, Input, Listbox, ListboxMsg, ListboxState, Orientation, Position,
    ReadingDirection, RovingFocusOptions, listbox,
};

/// The complete canonical input vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Previous vertical target.
    Up,
    /// Next vertical target.
    Down,
    /// Neighbour to the left.
    Left,
    /// Neighbour to the right.
    Right,
    /// Activate the target.
    Ok,
    /// Yield to the host route.
    Back,
}

/// A logically focusable group, independent of the host's styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// The vertical collection.
    Items,
    /// Interface language setting.
    Language,
    /// Cancel or retry.
    Task,
}

/// Action proposed to the host model after resolving input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// No command; presentation may still have changed.
    None,
    /// Select an item ID.
    Select(usize),
    /// Advance the interface language.
    Language,
    /// Activate the available task action.
    Task,
    /// Return to the host.
    Back,
}

/// Renderer-free input state. Only the owner's update drives mutations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    /// Immutable logical order of stable sample item IDs.
    count: usize,
    /// Bound primitive API.
    api: Listbox,
    /// Single source for focus and selection.
    state: ListboxState,
    /// Region that receives remote input.
    region: Region,
}

impl Control {
    /// Initialise the collection, restoring a valid stop and independently confirmed selection.
    #[must_use]
    pub fn new(count: usize, focused: Option<usize>, selected: Option<usize>) -> Self {
        let primitive = listbox(
            count,
            Controlled::Value(focused.map(Position)),
            RovingFocusOptions {
                orientation: Orientation::Vertical,
                reading: ReadingDirection::LeftToRight,
                edge: Edge::Yield,
            },
        );
        Self {
            count,
            api: primitive.api,
            state: primitive.state.restore_selection(selected.map(Position)),
            region: if count == 0 {
                Region::Language
            } else {
                Region::Items
            },
        }
    }

    /// Current group.
    #[must_use]
    pub const fn region(self) -> Region {
        self.region
    }
    /// Logical item count, independent of the viewport.
    #[must_use]
    pub const fn count(self) -> usize {
        self.count
    }
    /// Current listbox stop even when focus is in another group.
    #[must_use]
    pub fn focused(self) -> Option<usize> {
        self.state.focused().map(|position| position.0)
    }
    /// Controlled listbox selection.
    #[must_use]
    pub fn selected(self) -> Option<usize> {
        self.state.selected().map(|position| position.0)
    }

    /// Accept a selection or roll back to a confirmed value.
    pub fn reconcile(&mut self, selected: Option<usize>) {
        self.state = self.state.restore_selection(selected.map(Position));
    }

    /// Enter an available group. Recover to the language setting when its target no longer exists.
    pub fn focus(&mut self, region: Region, task_available: bool) {
        self.region = match region {
            Region::Task if !task_available => Region::Language,
            Region::Items if self.count == 0 => Region::Language,
            Region::Items | Region::Language | Region::Task => region,
        };
    }

    /// Activate a stable item ID supplied by the pointer or accessibility adapter.
    pub fn activate_item(&mut self, item: usize) -> Action {
        if item >= self.count {
            return Action::None;
        }
        *self = Self::new(self.count, Some(item), self.selected());
        self.list_input(Input::Press(Position(item)))
    }

    /// Resolve six-button input into primitive proposals and inter-group navigation.
    pub fn remote(&mut self, key: Key, task_available: bool) -> Action {
        match (self.region, key) {
            (_, Key::Back) => Action::Back,
            (Region::Items, Key::Up) => self.list_input(Input::Move(Direction::Up)),
            (Region::Items, Key::Down) => self.list_input(Input::Move(Direction::Down)),
            (Region::Items, Key::Ok) => self.list_input(Input::Ok),
            (Region::Language, Key::Ok) => Action::Language,
            (Region::Task, Key::Ok) => Action::Task,
            (Region::Items, Key::Right) | (Region::Task, Key::Up) => {
                self.focus(Region::Language, task_available);
                Action::None
            }
            (Region::Language, Key::Down) if task_available => {
                self.focus(Region::Task, task_available);
                Action::None
            }
            (Region::Task | Region::Language, Key::Left) => {
                self.focus(Region::Items, task_available);
                Action::None
            }
            _ => Action::None,
        }
    }

    /// Accept focus locally and forward a proposed selection to the screen update.
    fn list_input(&mut self, input: Input) -> Action {
        match self.api.input(self.state, input) {
            Some(msg @ ListboxMsg::Focus(_)) => {
                self.state = self.state.update(msg);
                Action::None
            }
            Some(ListboxMsg::Select(change)) => Action::Select(change.value.0),
            None => Action::None,
        }
    }
}
