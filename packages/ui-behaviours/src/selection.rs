//! Explicit single selection with a host-controlled value.
//! spec: docs/specs/selection.spec.md#rules
use ui_kernel::{Change, Position};

/// Options for the single-choice selection behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionOptions {
    /// Current selected position.
    pub value: Option<Position>,
}

/// Cause of a selection proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionReason {
    /// The user activated an item (item-press).
    ItemPress,
    /// Application code requested a value (imperative).
    Imperative,
}

/// Stateless selection operations bound to the current model snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionModel(SelectionOptions);

/// Exposes the single-choice behaviour for the current value.
#[must_use]
pub const fn create_selection(options: SelectionOptions) -> SelectionModel {
    SelectionModel(options)
}

impl SelectionModel {
    /// Proposes replacement only when the item is selectable and differs from the current value.
    #[must_use]
    pub fn choose(
        self,
        target: Position,
        selectable: bool,
        reason: SelectionReason,
    ) -> Option<Change<Position, SelectionReason>> {
        (selectable && self.0.value != Some(target)).then_some(Change {
            value: target,
            reason,
        })
    }
}
