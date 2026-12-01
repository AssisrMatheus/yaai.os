//! Accept an OK input on a virtual list's focused option.
//! spec: docs/specs/listbox.spec.md#rules
use ui_primitives::{
    Controlled, Edge, Input, ListboxPart, Orientation, Position, ReadingDirection,
    RovingFocusOptions, listbox,
};

/// The item indicator changes only when the host accepts selection.
fn main() {
    let options = RovingFocusOptions {
        orientation: Orientation::Vertical,
        reading: ReadingDirection::LeftToRight,
        edge: Edge::Yield,
    };
    let control = listbox(1_000_000, Controlled::Default(None), options);
    let next = control
        .api
        .input(control.state, Input::Ok)
        .map_or(control.state, |msg| control.state.update(msg));
    assert_eq!(
        next.item(Position(0)).map(|(_, indicator)| indicator),
        Some(ListboxPart::ItemIndicator { visible: true })
    );
}
