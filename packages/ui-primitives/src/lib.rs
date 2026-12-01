//! Manual single-choice listbox, shared by renderer adapters.
//! spec: docs/specs/listbox.spec.md#rules
#![no_std]
pub use ui_behaviours::roving_focus::{
    Direction, Edge, Orientation, ReadingDirection, RovingFocusOptions,
};
use ui_behaviours::roving_focus::{RovingFocusReason, bind_roving_focus, create_roving_focus};
use ui_behaviours::selection::{SelectionOptions, SelectionReason, create_selection};
use ui_kernel::{Change, Primitive, define_primitive};
pub use ui_kernel::{Controlled, Position};

/// The listbox's logical state; item order is supplied by the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListboxState {
    /// Total number of enabled options.
    count: usize,
    /// Current logical focus.
    focused: Option<Position>,
    /// Chosen option.
    selected: Option<Position>,
}

/// Manual single-choice listbox API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listbox(RovingFocusOptions);

/// Constructs an enabled listbox. Initial selection determines the entry stop.
#[must_use]
pub fn listbox(
    count: usize,
    value: Controlled<Option<Position>>,
    options: RovingFocusOptions,
) -> Primitive<ListboxState, Listbox> {
    let selected = value.initial().filter(|value| value.0 < count);
    define_primitive(
        ListboxState {
            count,
            focused: create_roving_focus(count, selected),
            selected,
        },
        Listbox(options),
    )
}

/// Input after the platform adapter maps remote, keyboard, gamepad or pointer events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Move along a physical axis.
    Move(Direction),
    /// Activate the focused option.
    Ok,
    /// Activate an option identified by a pointer or accessibility event.
    Press(Position),
    /// Return to the parent.
    Back,
}

/// Typed change request to route through the hosting model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListboxMsg {
    /// Move the logical stop.
    Focus(Change<Position, RovingFocusReason>),
    /// Choose an option.
    Select(Change<Position, SelectionReason>),
}

/// Named, accessible part data for a renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListboxPart {
    /// Listbox container and full logical count.
    Root {
        /// Total option count.
        count: usize,
    },
    /// A focusable option.
    Item {
        /// Position in the complete collection.
        position: Position,
        /// Whether this item holds the logical focus stop.
        focused: bool,
        /// Whether this item is selected.
        selected: bool,
    },
    /// The item's selection indicator.
    ItemIndicator {
        /// Whether the indicator belongs in the visual tree.
        visible: bool,
    },
}

impl Listbox {
    /// Convert input to a proposal. A host may refuse the proposal or route unused input elsewhere.
    #[must_use]
    pub fn input(self, state: ListboxState, input: Input) -> Option<ListboxMsg> {
        let target = match input {
            Input::Move(direction) => {
                return bind_roving_focus(self.0, state.count, state.focused, direction)
                    .map(ListboxMsg::Focus);
            }
            Input::Ok => state.focused?,
            Input::Press(position) => position,
            Input::Back => return None,
        };
        create_selection(SelectionOptions {
            value: state.selected,
        })
        .choose(target, target.0 < state.count, SelectionReason::ItemPress)
        .map(ListboxMsg::Select)
    }
}

impl ListboxState {
    /// Logical focus independent of the visible viewport.
    #[must_use]
    pub const fn focused(self) -> Option<Position> {
        self.focused
    }

    /// Current controlled selection.
    #[must_use]
    pub const fn selected(self) -> Option<Position> {
        self.selected
    }

    /// Reconcile the owner's confirmed value without moving focus.
    #[must_use]
    pub fn restore_selection(mut self, selected: Option<Position>) -> Self {
        if selected.is_none_or(|position| position.0 < self.count) {
            self.selected = selected;
        }
        self
    }

    /// Accept a proposal from the host. Ignore stale positions outside the current range.
    #[must_use]
    pub fn update(mut self, msg: ListboxMsg) -> Self {
        match msg {
            ListboxMsg::Focus(change) => {
                if change.value.0 < self.count {
                    self.focused = Some(change.value);
                }
            }
            ListboxMsg::Select(change) => {
                if change.value.0 < self.count {
                    self.selected = Some(change.value);
                }
            }
        }
        self
    }

    /// Describe the listbox root.
    #[must_use]
    pub const fn root(self) -> ListboxPart {
        ListboxPart::Root { count: self.count }
    }

    /// Describe a single item and its indicator, including an item outside the viewport.
    #[must_use]
    pub fn item(self, position: Position) -> Option<(ListboxPart, ListboxPart)> {
        let selected = self.selected == Some(position);
        (position.0 < self.count).then_some((
            ListboxPart::Item {
                position,
                focused: self.focused == Some(position),
                selected,
            },
            ListboxPart::ItemIndicator { visible: selected },
        ))
    }
}

#[cfg(test)]
mod tests {
    //! Verify the control's public update and part contracts.
    use super::*;

    /// Moving focus leaves selection alone until the owner's update accepts OK.
    #[test]
    fn manual_activation_keeps_selection_and_focus_independent() {
        let options = RovingFocusOptions {
            orientation: Orientation::Vertical,
            reading: ReadingDirection::RightToLeft,
            edge: Edge::Yield,
        };
        let control = listbox(2, Controlled::Value(Some(Position(0))), options);
        let state = control.state;
        let focused = control
            .api
            .input(state, Input::Move(Direction::Down))
            .map_or(state, |msg| state.update(msg));
        let item = Position(1);
        assert_eq!(
            focused.item(item).map(|(part, _)| part),
            Some(ListboxPart::Item {
                position: item,
                focused: true,
                selected: false
            })
        );
        let selected = control
            .api
            .input(focused, Input::Ok)
            .map_or(focused, |msg| focused.update(msg));
        assert_eq!(
            selected.item(item).map(|(_, indicator)| indicator),
            Some(ListboxPart::ItemIndicator { visible: true })
        );
        assert_eq!(selected.root(), ListboxPart::Root { count: 2 });
        let rolled_back = selected.restore_selection(None);
        assert_eq!(rolled_back.focused(), Some(item));
        assert_eq!(rolled_back.selected(), None);
        assert_eq!(selected.restore_selection(Some(Position(2))), selected);
        assert_eq!(control.api.input(selected, Input::Back), None);
        assert_eq!(control.api.input(selected, Input::Press(Position(2))), None);
        assert_eq!(selected.item(Position(2)), None);
    }
}
