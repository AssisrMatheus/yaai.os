//! Renderer-independent inputs for a collection and its focus indicator.
//! spec: docs/research/rendering-performance.md#linux-method

/// Count of backing items. Only one viewport is ever built.
const ITEMS: usize = 1_000_000;
/// Count of visible rows.
pub(crate) const ROWS: usize = 16;

/// The two positions of the focus indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Column {
    /// Initial focus.
    Left,
    /// Neighbouring item.
    Right,
}

/// Messages emitted by the platform's keyboard adapter.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Move {
    /// Focus an item in the current viewport.
    Focus(Column),
    /// Move down by one logical item.
    Down,
    /// Move up by one logical item.
    Up,
}

impl Move {
    /// Map the D-pad's four keys to typed actions.
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        match key {
            "left" => Some(Self::Focus(Column::Left)),
            "right" => Some(Self::Focus(Column::Right)),
            "down" => Some(Self::Down),
            "up" => Some(Self::Up),
            _ => None,
        }
    }
}

/// UI state, independent of window and input handles.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Model {
    /// First visible backing item.
    pub(crate) start: usize,
    /// Currently focused column.
    pub(crate) column: Column,
}

impl Model {
    /// Initial focus and viewport.
    pub(crate) const INITIAL: Self = Self {
        start: 0,
        column: Column::Left,
    };

    /// Apply one key and leave unrelated state intact.
    pub(crate) fn update(mut self, action: Move) -> Self {
        match action {
            Move::Focus(column) => self.column = column,
            Move::Up => self.start = self.start.saturating_sub(1),
            Move::Down => self.start = self.start.saturating_add(1).min(ITEMS - ROWS),
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A focus move in a scrolled viewport preserves the first visible backing item.
    #[test]
    fn focus_preserves_viewport() {
        let model = Model::INITIAL
            .update(Move::Down)
            .update(Move::Focus(Column::Right));
        assert_eq!(model.start, 1);
        assert_eq!(model.column, Column::Right);
    }
}
