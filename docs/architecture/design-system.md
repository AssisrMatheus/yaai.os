---
description: How to add, change and check tokens, components and modes.
tags: [architecture]
---

# One design system per theme

Each theme owns both its token vocabulary and the components that consume it. Share only the tier machinery. Define raw primitives privately. Give each semantic token a purpose and bind it to a primitive. Give a parent a component knob only when it needs to retune that one component. The knob resolves to a semantic purpose.

| Change                | Procedure and verification                                                                                                                                       |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Add a primitive       | Add a private typed raw value inside the owning theme, referenced only from semantic declarations. Compile consumer crates to check visibility.                  |
| Add a semantic token  | Choose kind, role, variant and state. Resolve to a primitive of the same kind. Check contrast and all modes.                                                     |
| Add a component token | Expose a typed knob limited to the component and resolving to a semantic token. Add the knob and an example to its document.                                     |
| Add a mode            | Override paired semantic surface and foreground together. Keep primitive scales stable and validate focus and contrast for each pair.                            |
| Rename or remove      | Change the type or field; compile every consumer and gallery case. For a generated set edit the export, regenerate, commit both, and compare fresh output in CI. |

Appearance belongs in tokens; direction, alignment and arrangement belong in structure. A plugin contributes logical content, intents and catalogue keys. Each theme maps supported capabilities to documented components and may omit incompatible contributions. This lets a rail and a vertical list host the same selection contract. A theme must make every action it elects to show operable with directions, OK and Back.

The compiler carries tier edges, nominal identities and exclusive variants. Workspace boundaries separate plugins, primitive controls and themes. Syntax checks cover raw appearance and hard-coded strings. Documentation checks and gallery coverage connect every component to its allowed combinations. Review the complete matrix in [[best-practices/design-tokens.rules]], [[best-practices/ui.rules]] and [[components/SKILL]].

The executable contracts are [[specs/token-machinery.spec]], [[specs/theme-contract.spec]] and [[specs/architecture-checks.spec]].
