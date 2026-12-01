//! A minimal primitive exercising roving focus independently of listbox.
//! spec: docs/specs/roving-focus.spec.md#rules
use allocation_counter::measure;
use ui_behaviours::roving_focus::{
    Direction, Edge, Orientation, ReadingDirection, RovingFocusOptions, RovingFocusReason,
    bind_roving_focus, create_roving_focus,
};
use ui_kernel::{Change, Position, define_primitive};

/// Logical entry and directional movement work equally far outside the viewport.
#[test]
fn remote_focus_uses_the_logical_order_without_allocating() {
    let group = define_primitive(
        Some(Position(900_000)),
        RovingFocusOptions {
            orientation: Orientation::Horizontal,
            reading: ReadingDirection::RightToLeft,
            edge: Edge::Yield,
        },
    );
    let measured = measure(|| {
        assert_eq!(
            bind_roving_focus(group.api, 1_000_000, group.state, Direction::Right),
            Some(Change {
                value: Position(899_999),
                reason: RovingFocusReason::ListNavigation
            })
        );
        assert_eq!(
            bind_roving_focus(group.api, 1_000_000, group.state, Direction::Left)
                .map(|change| change.value),
            Some(Position(900_001))
        );
    });
    assert_eq!(measured.count_total, 0);
    assert_eq!(group.state, Some(Position(900_000)));
}

/// Leave at a boundary or cross the boundary only when wrapping is enabled.
#[test]
fn edge_policy_and_orientation_control_which_arrows_the_host_receives() {
    let options = RovingFocusOptions {
        orientation: Orientation::Vertical,
        reading: ReadingDirection::RightToLeft,
        edge: Edge::Yield,
    };
    let wrap = RovingFocusOptions {
        edge: Edge::Wrap,
        ..options
    };
    assert_eq!(create_roving_focus(0, Some(Position(2))), None);
    assert_eq!(create_roving_focus(2, Some(Position(7))), Some(Position(0)));
    assert_eq!(
        bind_roving_focus(options, 2, Some(Position(0)), Direction::Right),
        None
    );
    assert_eq!(
        bind_roving_focus(options, 2, Some(Position(0)), Direction::Up),
        None
    );
    assert_eq!(
        bind_roving_focus(wrap, 2, Some(Position(0)), Direction::Up).map(|c| c.value),
        Some(Position(1))
    );
    assert_eq!(
        bind_roving_focus(wrap, 2, Some(Position(1)), Direction::Down).map(|c| c.value),
        Some(Position(0))
    );
    assert_eq!(
        bind_roving_focus(wrap, 1, Some(Position(0)), Direction::Down),
        None
    );
}
