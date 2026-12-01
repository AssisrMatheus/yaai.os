//! Logical movement along one axis of a collection.
//! spec: docs/specs/roving-focus.spec.md#rules
use ui_kernel::{Change, Position};

/// Physical direction pressed by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Toward the top.
    Up,
    /// Toward the bottom.
    Down,
    /// Toward the left edge.
    Left,
    /// Toward the right edge.
    Right,
}

/// Physical axis of the group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Items follow the reading direction.
    Horizontal,
    /// Items follow top-to-bottom order.
    Vertical,
}

/// Reading direction of this group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingDirection {
    /// Inline order starts at the left edge.
    LeftToRight,
    /// Inline order starts at the right edge.
    RightToLeft,
}

/// How focus moves at the ends of the group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Let the parent handle the direction.
    Yield,
    /// Move to the opposite end.
    Wrap,
}

/// Configuration of a one-axis focus group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RovingFocusOptions {
    /// Group orientation.
    pub orientation: Orientation,
    /// Locale-specific inline order.
    pub reading: ReadingDirection,
    /// End-of-group behaviour.
    pub edge: Edge,
}

/// Why a focus stop would change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RovingFocusReason {
    /// Directional input moved through a collection (list-navigation).
    ListNavigation,
}

/// Selects a valid remembered stop or enters at the first item.
#[must_use]
pub fn create_roving_focus(count: usize, remembered: Option<Position>) -> Option<Position> {
    (count != 0).then(|| {
        remembered
            .filter(|stop| stop.0 < count)
            .unwrap_or(Position(0))
    })
}

/// Proposes a new stop for one directional input without touching the model.
#[must_use]
pub fn bind_roving_focus(
    options: RovingFocusOptions,
    count: usize,
    current: Option<Position>,
    direction: Direction,
) -> Option<Change<Position, RovingFocusReason>> {
    let forward = match (options.orientation, direction) {
        (Orientation::Vertical, Direction::Down) => true,
        (Orientation::Vertical, Direction::Up) => false,
        (Orientation::Horizontal, Direction::Right) => {
            options.reading == ReadingDirection::LeftToRight
        }
        (Orientation::Horizontal, Direction::Left) => {
            options.reading == ReadingDirection::RightToLeft
        }
        (Orientation::Vertical, Direction::Left | Direction::Right)
        | (Orientation::Horizontal, Direction::Up | Direction::Down) => return None,
    };
    let last = count.checked_sub(1)?;
    let Position(index) = create_roving_focus(count, current)?;
    let next = if forward {
        index.checked_add(1).filter(|&next| next <= last)
    } else {
        index.checked_sub(1)
    };
    let value =
        next.or_else(|| (options.edge == Edge::Wrap).then_some(if forward { 0 } else { last }))?;
    (value != index).then_some(Change {
        value: Position(value),
        reason: RovingFocusReason::ListNavigation,
    })
}
