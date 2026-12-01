//! Request an explicit selection.
//! spec: docs/specs/selection.spec.md#rules
use ui_behaviours::selection::{SelectionOptions, SelectionReason, create_selection};
use ui_kernel::Position;

/// An item press requests a value whose acceptance belongs to the host.
fn main() {
    let selection = create_selection(SelectionOptions { value: None });
    let change = selection.choose(Position(2), true, SelectionReason::ItemPress);
    assert_eq!(change.map(|change| change.value), Some(Position(2)));
}
