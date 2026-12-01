//! A minimal controlled primitive exercising selection without a listbox.
//! spec: docs/specs/selection.spec.md#rules
use ui_behaviours::selection::{SelectionOptions, SelectionReason, create_selection};
use ui_kernel::{Change, Position, define_primitive};

/// An owner can refuse a proposal, and ineligible or repeated choices never change the value.
#[test]
fn selection_is_controlled_and_preserves_the_reason() {
    let initial = Some(Position(1));
    let fixture = define_primitive(
        initial,
        create_selection(SelectionOptions { value: initial }),
    );
    let eligible = fixture
        .api
        .choose(Position(0), true, SelectionReason::ItemPress);
    assert_eq!(
        eligible,
        Some(Change {
            value: Position(0),
            reason: SelectionReason::ItemPress
        })
    );
    assert_eq!(fixture.state, initial);
    assert_eq!(
        fixture
            .api
            .choose(Position(1), true, SelectionReason::ItemPress),
        None
    );
    assert_eq!(
        fixture
            .api
            .choose(Position(0), false, SelectionReason::Imperative),
        None
    );
}
