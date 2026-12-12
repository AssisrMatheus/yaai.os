# Vision theme tokens

Vision owns the renderer-independent palette, typography, dimensions and component knobs.

Run `cargo test -p theme-vision` to check contrast, mode geometry and token ownership.

Use `theme_vision::semantics::semantics(Mode::Glass)` or `Mode::Opaque` in a native composition root.
The [Vision roles](../../docs/specs/token-machinery.spec.md#vision-roles) map purposes to accessors.
Resolve colour pairs together at the renderer boundary.
