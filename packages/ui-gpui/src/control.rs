//! Native control semantics shared by both theme projections.
//! spec: docs/specs/gpui-adapter.spec.md

use gpui::{App, ClickEvent, CursorStyle, Role, Window, prelude::*};

/// Bind cursor feedback to the semantic role at the native hit target.
/// INV-UI-008
pub(super) trait NativeControl: StatefulInteractiveElement + Styled + Sized {
    /// Assign the accessible role and its native cursor together.
    fn control(self, role: Role) -> Self {
        let element = self.role(role);
        if matches!(
            role,
            Role::Button
                | Role::ListBoxOption
                | Role::Link
                | Role::CheckBox
                | Role::RadioButton
                | Role::Switch
                | Role::ComboBox
                | Role::DefaultButton
                | Role::Tab
                | Role::MenuItem
                | Role::MenuItemRadio
                | Role::MenuItemCheckBox
        ) {
            element.cursor(CursorStyle::PointingHand)
        } else if matches!(
            role,
            Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::EmailInput
                | Role::PasswordInput
                | Role::UrlInput
                | Role::PhoneNumberInput
                | Role::NumberInput
                | Role::EditableComboBox
        ) {
            element.cursor(CursorStyle::IBeam)
        } else {
            element
        }
    }

    /// A gallery specimen carries option semantics without advertising a live action.
    fn option_preview(self) -> Self {
        self.role(Role::ListBoxOption)
    }

    /// Expose an unavailable target and shield controls behind it.
    fn unavailable(self) -> Self {
        self.cursor(CursorStyle::OperationNotAllowed)
            .block_mouse_except_scroll()
            .a11y_synthetic_children(|tree| tree.parent_node().set_disabled())
    }

    /// Only an available control receives an activation handler.
    fn activate(
        self,
        role: Role,
        available: bool,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let control = self.control(role);
        if available {
            control.on_click(listener)
        } else {
            control.unavailable()
        }
    }
}

impl<T: StatefulInteractiveElement + Styled> NativeControl for T {}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::div;

    /// Every use inherits the cursor from the native control, including state overrides.
    #[test]
    fn controls_project_cursor_feedback_from_role_and_availability() {
        for (role, cursor) in [
            (Role::Button, CursorStyle::PointingHand),
            (Role::ListBoxOption, CursorStyle::PointingHand),
            (Role::TextInput, CursorStyle::IBeam),
        ] {
            let mut control = div().id("control").control(role);
            assert_eq!(control.style().mouse_cursor, Some(cursor));
            assert_eq!(
                control.unavailable().style().mouse_cursor,
                Some(CursorStyle::OperationNotAllowed)
            );
        }
    }
}
