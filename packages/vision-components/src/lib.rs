//! Choice component and theme-owned route.
//! spec: docs/specs/vision-flow.spec.md
//! spec: docs/components/vision-choice.component.md#api
#![no_std]

pub use ui_primitives::Position;
use ui_primitives::{ListboxPart, ListboxState};

/// The supported presentations of this option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Variant {
    /// Full-size row.
    #[default]
    Standard,
    /// Compact row.
    Compact,
}

/// Exclusive interaction state. Unavailable options cannot also hold focus.
///
/// ```
/// use vision_components::{OptionPart, Selection, State};
/// use ui_primitives::Position;
/// let _ = OptionPart { name: "", count: 1, position: Position(0),
///     state: State::Focused, selection: Selection::Selected };
/// ```
///
/// ```compile_fail,E0308
/// use vision_components::{OptionPart, Selection, State};
/// use ui_primitives::Position;
/// let _ = OptionPart { name: "", count: 1, position: Position(0),
///     state: (State::Focused, State::Unavailable), selection: Selection::Selected };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    /// Available and outside focus.
    #[default]
    Enabled,
    /// Available and holding focus.
    Focused,
    /// Omitted from the available focus stops.
    Unavailable,
}

/// The controlled selection, independent of focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Selection {
    /// Holds the selected indicator.
    Selected,
    /// Leaves the indicator empty.
    Unselected,
}

/// The option role's translated name, collection position and accessible state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionPart<'a> {
    /// Localised visible and spoken name.
    pub name: &'a str,
    /// Zero-based position in the complete logical collection.
    pub position: Position,
    /// Total logical options, including offscreen siblings.
    pub count: usize,
    /// Availability and focus.
    pub state: State,
    /// Indicator and accessible selection.
    pub selection: Selection,
}

impl<'a> OptionPart<'a> {
    /// Projects the root, item and indicator of a live primitive in constant time.
    #[must_use]
    pub fn from_listbox(name: &'a str, model: ListboxState, position: Position) -> Option<Self> {
        let ListboxPart::Root { count } = model.root() else {
            return None;
        };
        let (ListboxPart::Item { focused, .. }, ListboxPart::ItemIndicator { visible }) =
            model.item(position)?
        else {
            return None;
        };
        Some(Self {
            name,
            count,
            position,
            state: if focused {
                State::Focused
            } else {
                State::Enabled
            },
            selection: if visible {
                Selection::Selected
            } else {
                Selection::Unselected
            },
        })
    }
}

/// Location restored when the hosted screen yields Back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The theme's collection entry target.
    Home,
    /// The hosted plugin screen.
    Collection,
}

/// A host transition requested by activation or the hosted screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteMsg {
    /// Activate the category.
    Open,
    /// Leave the collection and restore the category.
    Return,
}

impl Route {
    /// Whether the host should project the collection.
    #[must_use]
    pub const fn collection(self) -> bool {
        matches!(self, Self::Collection)
    }

    /// Computes the initial route from contribution availability.
    #[must_use]
    pub const fn entry(available: bool) -> Self {
        if available {
            Self::Collection
        } else {
            Self::Home
        }
    }

    /// Accepts an entry or return request, rechecking contribution availability.
    #[must_use]
    pub const fn update(self, msg: RouteMsg, available: bool) -> Self {
        match msg {
            RouteMsg::Open if available => Self::Collection,
            RouteMsg::Open | RouteMsg::Return => Self::Home,
        }
    }
}

/// Modes supported by the owning theme.
pub use theme_vision::semantics::Mode;

impl Variant {
    /// All supported values, in gallery order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Compact];
}

impl State {
    /// All supported values, in gallery order.
    pub const ALL: [Self; 3] = [Self::Enabled, Self::Focused, Self::Unavailable];
}

impl Selection {
    /// All supported values, in gallery order.
    pub const ALL: [Self; 2] = [Self::Unselected, Self::Selected];
}

/// A complete example before the host supplies its translated name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Example {
    /// Presentation density.
    pub variant: Variant,
    /// Exclusive interaction state.
    pub state: State,
    /// Persistent selection.
    pub selection: Selection,
    /// Panel material.
    pub mode: Mode,
}

/// Number of examples before translation.
pub const EXAMPLE_COUNT: usize =
    Mode::ALL.len() * Variant::ALL.len() * State::ALL.len() * Selection::ALL.len();

/// Stable order shared by the gallery checker and native viewer.
pub fn examples(
    modes: [Mode; Mode::ALL.len()],
    variants: [Variant; Variant::ALL.len()],
    states: [State; State::ALL.len()],
    selections: [Selection; Selection::ALL.len()],
) -> impl Iterator<Item = Example> {
    modes.into_iter().flat_map(move |mode| {
        variants.into_iter().flat_map(move |variant| {
            states.into_iter().flat_map(move |state| {
                selections.into_iter().map(move |selection| Example {
                    variant,
                    state,
                    selection,
                    mode,
                })
            })
        })
    })
}

pub use theme_vision::semantics::{Semantics, semantics};
use theme_vision::{
    Vision,
    knobs::{Choice, option_edge},
};
use token_kit::{
    kind::{Colour, Length},
    pair::Pair,
    tier::{Knob, Semantic},
};

/// Vertical row with a leading selection mark.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    /// Structural presentation chosen by the caller.
    pub variant: Variant,
    /// Named accessible option and its selection indicator.
    pub option: OptionPart<'a>,
    /// Surface paired with the foreground drawn on it.
    pub colours: Pair<Vision>,
    /// Semantic-backed edge for the current interaction state.
    pub edge: Knob<Vision, Colour, Choice>,
    /// Selection marker remains distinguishable over either fill.
    pub mark: Semantic<Vision, Colour>,
    /// Semantic corner radius.
    pub radius: Semantic<Vision, Length>,
}

/// Projects the themed appearance from the option parts without changing logical state.
#[must_use]
pub const fn describe(variant: Variant, option: OptionPart<'_>, tokens: Semantics) -> Row<'_> {
    let edge = option_edge(tokens);
    Row {
        variant,
        option,
        colours: match option.state {
            State::Focused => tokens.colour_focused(),
            State::Enabled | State::Unavailable => tokens.colour_content(),
        },
        mark: match option.state {
            State::Focused => tokens.colour_focused().foreground(),
            State::Enabled | State::Unavailable => tokens.colour_accent(),
        },
        edge: match option.state {
            State::Focused => edge.retune(tokens.colour_edge_focused()),
            State::Enabled | State::Unavailable => edge,
        },
        radius: tokens.radius_option(),
    }
}

impl OptionPart<'_> {
    /// Routes pointer or accessibility activation through the same primitive as OK.
    #[must_use]
    pub const fn activate(self) -> Option<ui_primitives::Input> {
        match self.state {
            State::Unavailable => None,
            State::Enabled | State::Focused => Some(ui_primitives::Input::Press(self.position)),
        }
    }
}

#[cfg(test)]
mod tests {
    //! Replay manual activation and theme-owned entry and return.
    use super::*;
    use ui_primitives::{
        Controlled, Direction, Edge, Input, Orientation, ReadingDirection, RovingFocusOptions,
        listbox,
    };

    /// spec: docs/components/vision-choice.component.md#input-and-accessibility
    #[test]
    fn moving_focus_preserves_selection_until_ok() {
        let list = listbox(
            2,
            Controlled::Value(Some(Position(0))),
            RovingFocusOptions {
                orientation: Orientation::Vertical,
                reading: ReadingDirection::LeftToRight,
                edge: Edge::Yield,
            },
        );
        let state = list.state;
        let moved = list
            .api
            .input(state, Input::Move(Direction::Down))
            .map_or(state, |msg| state.update(msg));
        let part = OptionPart::from_listbox("B", moved, Position(1));
        assert_eq!(
            part.map(|part| (part.state, part.selection)),
            Some((State::Focused, Selection::Unselected))
        );
        assert_eq!(list.api.input(moved, Input::Back), None);
        let accepted = list
            .api
            .input(moved, Input::Ok)
            .map_or(moved, |msg| moved.update(msg));
        assert_eq!(
            OptionPart::from_listbox("B", accepted, Position(1)).map(|p| p.selection),
            Some(Selection::Selected)
        );
        assert!(
            list.api
                .input(accepted, Input::Move(Direction::Up))
                .is_some()
        );
        assert!(OptionPart::from_listbox("X", accepted, Position(2)).is_none());
    }

    /// spec: docs/components/vision-choice.component.md#api
    #[test]
    fn theme_owns_entry_and_restores_the_category() {
        assert_eq!(Route::entry(false), Route::Home);
        assert_eq!(Route::entry(true), Route::Collection);
        assert_eq!(Route::Home.update(RouteMsg::Open, false), Route::Home);
        let route = Route::Home.update(RouteMsg::Open, true);
        assert_eq!(route, Route::Collection);
        assert_eq!(route.update(RouteMsg::Return, true), Route::Home);
    }
}
