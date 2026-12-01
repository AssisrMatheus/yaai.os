//! Move right in a right-to-left group.
//! spec: docs/specs/roving-focus.spec.md#rules
use ui_behaviours::roving_focus::{
    Direction, Edge, Orientation, ReadingDirection, RovingFocusOptions, bind_roving_focus,
};
use ui_kernel::Position;

/// The physical right arrow moves toward the previous logical position.
fn main() {
    let options = RovingFocusOptions {
        orientation: Orientation::Horizontal,
        reading: ReadingDirection::RightToLeft,
        edge: Edge::Yield,
    };
    let proposal = bind_roving_focus(options, 3, Some(Position(1)), Direction::Right);
    assert_eq!(proposal.map(|change| change.value), Some(Position(0)));
}
