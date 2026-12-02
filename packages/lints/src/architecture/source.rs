//! Syntax checks for pure Rust, component interaction and visible copy.
//! spec: docs/specs/architecture-checks.spec.md#layer-graph
use proc_macro2::{Span, TokenStream, TokenTree};
use std::collections::BTreeMap;
use syn::{
    Expr, File, Ident, ItemFn, ItemMod, Lit, Macro,
    spanned::Spanned,
    visit::{self, Visit},
};

/// Capabilities of the file's owning workspace.
#[derive(Debug, Clone, Copy)]
pub enum Surface {
    /// Pure logic may not read ambient inputs.
    Pure,
    /// Pure host reducer embedded in the renderer workspace.
    Host,
    /// Pure screen or component, with a semantic presentation contract.
    Presentation,
    /// Contribution package with no ownership of visual values.
    Plugin,
    /// Impure renderer translates native events and presents catalogue text.
    Renderer,
    /// Shared native control binding owns the raw GPUI role and click APIs.
    NativeControl,
}

/// One stable rule diagnostic with its source line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Issue {
    /// Diagnostic binding name.
    pub lint: &'static str,
    /// One-based source line.
    pub line: usize,
}

/// Inspect production syntax and retain source locations.
#[must_use]
pub fn issues(file: &File, surface: Surface, library_root: bool) -> Vec<Issue> {
    let mut visitor = Inspector {
        surface,
        issues: Vec::new(),
        text_bindings: Vec::new(),
    };
    if library_root
        && matches!(surface, Surface::Pure | Surface::Presentation)
        && !file.attrs.iter().any(|attr| attr.path().is_ident("no_std"))
    {
        visitor.issues.push(Issue {
            lint: "yaai::pure-source",
            line: 1,
        });
    }
    visitor.visit_file(file);
    visitor.issues.sort_unstable();
    visitor.issues.dedup();
    visitor.issues
}

/// AST visitor excludes documentation, test fixtures and attributes from displayed-copy checks.
struct Inspector {
    /// Capabilities of this source file.
    surface: Surface,
    /// Lexical scopes of local bindings known to contain raw displayed text.
    text_bindings: Vec<BTreeMap<String, bool>>,
    /// Diagnostics in visit order.
    issues: Vec<Issue>,
}

impl Inspector {
    /// Attach a diagnostic at the offending syntax.
    fn record(&mut self, lint: &'static str, span: Span) {
        self.issues.push(Issue {
            lint,
            line: span.start().line,
        });
    }

    /// Enforce ambient API restrictions even for renamed imports and nested macro input.
    fn identifier(&mut self, name: &str, span: Span) {
        if matches!(
            self.surface,
            Surface::Pure | Surface::Presentation | Surface::Host
        ) && matches!(
            name,
            "std"
                | "env"
                | "option_env"
                | "include"
                | "include_bytes"
                | "include_str"
                | "asm"
                | "global_asm"
                | "thread_local"
                | "UnsafeCell"
                | "Cell"
                | "RefCell"
                | "OnceCell"
                | "atomic"
                | "AtomicBool"
                | "AtomicUsize"
                | "rdtsc"
                | "_rdtsc"
                | "getrandom"
        ) {
            self.record("yaai::pure-source", span);
        }
        if matches!(self.surface, Surface::Presentation | Surface::Plugin) {
            if matches!(
                name,
                "rgb"
                    | "rgba"
                    | "hsla"
                    | "Hsla"
                    | "Srgb"
                    | "Milliseconds"
                    | "box_shadow"
                    | "BoxShadow"
                    | "Easing"
                    | "Rgba"
                    | "FontWeight"
                    | "Primitive"
            ) || matches!(self.surface, Surface::Presentation)
                && matches!(
                    name,
                    "from_millis" | "from_secs" | "from_secs_f32" | "from_secs_f64"
                )
            {
                self.record("yaai::raw-visual", span);
            }
            if matches!(
                name,
                "on_key_down"
                    | "on_key_up"
                    | "on_mouse_down"
                    | "on_mouse_up"
                    | "on_mouse_move"
                    | "on_scroll_wheel"
                    | "on_drag"
                    | "on_press"
                    | "on_pointer_down"
                    | "on_touch_start"
                    | "focus_handle"
                    | "set_timeout"
            ) {
                self.record("yaai::control-input", span);
            }
        }
    }

    /// Inspect tokens inside macros; the ordinary Rust visitor sees only the invocation path.
    fn macro_tokens(&mut self, stream: TokenStream) {
        for token in stream {
            match token {
                TokenTree::Ident(name) => {
                    let id = name.to_string();
                    self.identifier(&id, name.span());
                    if matches!(self.surface, Surface::Host)
                        && matches!(
                            id.as_str(),
                            "crate"
                                | "super"
                                | "gpui"
                                | "yaai_services"
                                | "yaai_command_runner"
                                | "tokio"
                                | "println"
                                | "eprintln"
                                | "print"
                                | "eprint"
                                | "dbg"
                                | "Launch"
                        )
                    {
                        self.record("yaai::pure-source", name.span());
                    }
                }
                TokenTree::Group(group) => self.macro_tokens(group.stream()),
                TokenTree::Literal(lit)
                    if matches!(self.surface, Surface::Presentation)
                        && syn::parse_str::<syn::LitStr>(&lit.to_string()).is_ok() =>
                {
                    self.record("yaai::visible-copy", lit.span());
                }
                TokenTree::Literal(_) | TokenTree::Punct(_) => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for Inspector {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.text_bindings.push(BTreeMap::new());
        visit::visit_block(self, block);
        let _ = self.text_bindings.pop();
    }
    fn visit_local(&mut self, local: &'ast syn::Local) {
        visit::visit_local(self, local);
        if let syn::Pat::Ident(binding) = &local.pat {
            let raw = local
                .init
                .as_ref()
                .is_some_and(|init| literal_copy(&init.expr, &self.text_bindings));
            if let Some(scope) = self.text_bindings.last_mut() {
                let _ = scope.insert(binding.ident.to_string(), raw);
            }
        }
    }
    fn visit_expr_assign(&mut self, assign: &'ast syn::ExprAssign) {
        visit::visit_expr_assign(self, assign);
        if let Expr::Path(path) = assign.left.as_ref()
            && let Some(name) = path.path.get_ident()
        {
            let raw = literal_copy(&assign.right, &self.text_bindings);
            if let Some(previous) = self
                .text_bindings
                .iter_mut()
                .rev()
                .find_map(|scope| scope.get_mut(&name.to_string()))
            {
                *previous = raw;
            }
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        if matches!(self.surface, Surface::Host) && !host_import(&item.tree, &[]) {
            self.record("yaai::pure-source", item.span());
        }
        visit::visit_item_use(self, item);
    }
    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        if matches!(self.surface, Surface::Host) {
            self.record("yaai::pure-source", item.span());
        }
        visit::visit_item_extern_crate(self, item);
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if matches!(self.surface, Surface::Host)
            && path.segments.len() > 1
            && let Some(first) = path.segments.first()
        {
            let root = first.ident.to_string();
            if root == "Launch"
                || root == "Theme"
                    && !path
                        .segments
                        .last()
                        .is_some_and(|s| s.ident == "Hearth" || s.ident == "Orbit")
                || root.starts_with(char::is_lowercase)
                    && !host_unit(&root)
                    && !matches!(root.as_str(), "hearth" | "orbit" | "usize" | "u64" | "u32")
            {
                self.record("yaai::pure-source", path.span());
            }
        }
        visit::visit_path(self, path);
    }
    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        if matches!(
            self.surface,
            Surface::Pure | Surface::Presentation | Surface::Host
        ) && attr.path().is_ident("path")
        {
            self.record("yaai::pure-source", attr.span());
        }
    }
    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        if !item.attrs.iter().any(|attr| {
            attr.path().is_ident("cfg")
                && attr.parse_args::<Ident>().is_ok_and(|cond| cond == "test")
        }) {
            if matches!(self.surface, Surface::Host) && item.content.is_none() {
                self.record("yaai::pure-source", item.span());
            }
            visit::visit_item_mod(self, item);
        }
    }
    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        if !item.attrs.iter().any(|attr| attr.path().is_ident("test")) {
            visit::visit_item_fn(self, item);
        }
    }
    fn visit_ident(&mut self, id: &'ast Ident) {
        self.identifier(&id.to_string(), id.span());
    }
    fn visit_item_foreign_mod(&mut self, item: &'ast syn::ItemForeignMod) {
        if matches!(
            self.surface,
            Surface::Pure | Surface::Presentation | Surface::Host
        ) {
            self.record("yaai::pure-source", item.span());
        }
    }
    fn visit_lit_str(&mut self, lit: &'ast syn::LitStr) {
        if matches!(self.surface, Surface::Presentation) {
            self.record("yaai::visible-copy", lit.span());
        } else if matches!(self.surface, Surface::Plugin)
            && lit.value().strip_prefix('#').is_some_and(|v| {
                matches!(v.len(), 3 | 4 | 6 | 8) && v.bytes().all(|b| b.is_ascii_hexdigit())
            })
        {
            self.record("yaai::raw-visual", lit.span());
        }
    }
    fn visit_macro(&mut self, mac: &'ast Macro) {
        if matches!(self.surface, Surface::Host) && !mac.path.is_ident("matches") {
            self.record("yaai::pure-source", mac.span());
        }
        self.visit_path(&mac.path);
        self.macro_tokens(mac.tokens.clone());
    }
    fn visit_field_value(&mut self, field: &'ast syn::FieldValue) {
        if matches!(
            self.surface,
            Surface::Renderer | Surface::NativeControl | Surface::Plugin
        ) && let syn::Member::Named(name) = &field.member
            && matches!(
                name.to_string().as_str(),
                "label" | "title" | "description" | "placeholder" | "accessible_name" | "tooltip"
            )
            && literal_copy(&field.expr, &self.text_bindings)
        {
            self.record("yaai::visible-copy", field.expr.span());
        }
        visit::visit_field_value(self, field);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        if matches!(self.surface, Surface::Renderer)
            && (call.method == "role" || call.method == "on_click")
        {
            self.record("yaai::control-input", call.method.span());
        }
        if matches!(self.surface, Surface::Presentation | Surface::Plugin)
            && (call.method.to_string().starts_with("rounded_")
                || matches!(
                    call.method.to_string().as_str(),
                    "rounded"
                        | "border_radius"
                        | "font_size"
                        | "text_size"
                        | "text_color"
                        | "bg"
                        | "duration"
                        | "shadow"
                        | "border_color"
                ) && call.args.iter().any(raw_number))
        {
            self.record("yaai::raw-visual", call.span());
        }
        if matches!(
            self.surface,
            Surface::Renderer | Surface::NativeControl | Surface::Plugin
        ) && matches!(
            call.method.to_string().as_str(),
            "child"
                | "text"
                | "label"
                | "aria_label"
                | "tooltip"
                | "placeholder"
                | "set_title"
                | "accessible_name"
        ) && call
            .args
            .iter()
            .any(|arg| literal_copy(arg, &self.text_bindings))
        {
            self.record("yaai::visible-copy", call.span());
        }
        visit::visit_expr_method_call(self, call);
    }
}

/// Detect literal appearance arguments even beneath a unit conversion.
fn raw_number(expr: &Expr) -> bool {
    if let Expr::Lit(value) = expr {
        matches!(value.lit, Lit::Int(_) | Lit::Float(_) | Lit::Str(_))
    } else if let Expr::Call(call) = expr {
        call.args.iter().any(raw_number)
    } else if let Expr::Unary(unary) = expr {
        raw_number(&unary.expr)
    } else {
        false
    }
}

/// Raw literal text in a presentation sink, including trivial conversions and formatting.
fn literal_copy(expr: &Expr, scopes: &[BTreeMap<String, bool>]) -> bool {
    if let Expr::Lit(value) = expr {
        matches!(value.lit, Lit::Str(_))
    } else if let Expr::Path(path) = expr {
        path.path
            .get_ident()
            .and_then(|name| scopes.iter().rev().find_map(|s| s.get(&name.to_string())))
            .copied()
            .unwrap_or(false)
    } else if let Expr::MethodCall(call) = expr {
        match call.method.to_string().as_str() {
            "to_owned" | "to_string" | "into" | "clone" | "as_str" => {
                literal_copy(&call.receiver, scopes)
            }
            "unwrap_or" => call.args.iter().any(|arg| literal_copy(arg, scopes)),
            _ => false,
        }
    } else if let Expr::Reference(reference) = expr {
        literal_copy(&reference.expr, scopes)
    } else if let Expr::Paren(paren) = expr {
        literal_copy(&paren.expr, scopes)
    } else if let Expr::Macro(mac) = expr {
        mac.mac.path.is_ident("format") || mac.mac.path.is_ident("concat")
    } else if let Expr::Call(call) = expr {
        matches!(call.func.as_ref(),Expr::Path(path) if path.path.segments.last().is_some_and(|n|n.ident=="from"))
            && call.args.len() == 1
            && call.args.iter().any(|arg| literal_copy(arg, scopes))
    } else {
        false
    }
}

/// Pure units available inside the mixed renderer host.
fn host_unit(name: &str) -> bool {
    matches!(
        name,
        "core"
            | "alloc"
            | "ui_primitives"
            | "yaai_sample_library"
            | "hearth_components"
            | "orbit_components"
    )
}

/// Walk grouped and renamed imports. The two launch types are plain configuration data.
fn host_import(tree: &syn::UseTree, prefix: &[String]) -> bool {
    match tree {
        syn::UseTree::Path(path) => {
            let mut next = prefix.to_vec();
            next.push(path.ident.to_string());
            host_import(&path.tree, &next)
        }
        syn::UseTree::Group(group) => group.items.iter().all(|item| host_import(item, prefix)),
        syn::UseTree::Name(name) => {
            let name = name.ident.to_string();
            prefix
                .first()
                .map_or_else(|| host_unit(&name), |root| host_unit(root))
                || prefix == ["crate", "launch"] && matches!(name.as_str(), "Launch" | "Theme")
        }
        syn::UseTree::Rename(rename) => prefix.first().map_or_else(
            || host_unit(&rename.ident.to_string()),
            |root| host_unit(root),
        ),
        syn::UseTree::Glob(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The mixed renderer module cannot reach sibling effects by alias, import or qualified call.
    #[test]
    fn host_reducer_has_a_pure_module_boundary() {
        for code in [
            "use gpui::App as Data;",
            "fn update(){ matches!(crate::runtime::read(), 0); }",
            "use crate::runtime::IO as Data;",
            "fn update(){ yaai_services::save(); }",
            "fn update(){ std::time::Instant::now(); }",
            "fn update(){ crate::service::fetch(); }",
            r#"fn update(){ println!("x"); }"#,
            "use crate::launch::{Launch as Helper};",
            "fn update(){ Launch::parse(); }",
        ] {
            let count = syn::parse_file(code).map(|file| issues(&file, Surface::Host, false).len());
            assert!(count.is_ok_and(|value| value > 0), "{code}");
        }
    }

    /// Plugin protocol identifiers and pacing intervals are legal, but visual values and visible copy are not.
    #[test]
    fn plugin_contributions_cannot_embed_look_or_label() {
        let parsed = syn::parse_file(
            r##"fn register(){id("library"); let pause=Duration::from_secs(2); let fill="#ffffaa"; let item=Setting { label:"Language".into() };}"##,
        );
        let keys = parsed.ok().map(|file| {
            issues(&file, Surface::Plugin, false)
                .into_iter()
                .map(|finding| finding.lint)
                .collect::<Vec<_>>()
        });
        assert_eq!(keys, Some(vec!["yaai::raw-visual", "yaai::visible-copy"]));
    }
    /// Raw native bindings belong only to the shared control module.
    #[test]
    fn renderer_controls_inherit_pointer_feedback() {
        let syntax =
            syn::parse_file("fn draw(role: Role){ el.control(role);\n el.role(R::Button);\n el.on_click(handler); }").unwrap();
        assert_eq!(issues(&syntax, Surface::Renderer, false).len(), 2);
        assert_eq!(issues(&syntax, Surface::NativeControl, false), vec![]);
    }

    /// Parsing actual Rust catches qualified and renamed APIs while ignoring test text.
    #[test]
    fn pure_sources_and_control_misuse_have_bound_diagnostics() {
        let findings = syn::parse_file(
            r#"#![no_std]
use std::{fs as files, time::Instant as Timer};
fn make() { let _=rgba(0xff00ff); a.on_key_down(f); let title="Save"; }
#[cfg(test)] mod checks { fn demo() { let label="test"; } }
"#,
        )
        .map(|syntax| issues(&syntax, Surface::Presentation, true));
        assert_eq!(
            findings
                .map(|rows| rows.into_iter().map(|row| row.lint).collect::<Vec<_>>())
                .ok(),
            Some(vec![
                "yaai::control-input",
                "yaai::pure-source",
                "yaai::raw-visual",
                "yaai::visible-copy"
            ])
        );
        let renderer =
            syn::parse_file(r#"fn draw(){ let raw="Save"; part.child(raw.to_owned()); part.id("stable"); part.child(action(catalogue_text, "control-id")); }"#)
                .map(|syntax| issues(&syntax, Surface::Renderer, false));
        assert_eq!(
            renderer.ok(),
            Some(vec![Issue {
                lint: "yaai::visible-copy",
                line: 1
            }])
        );
    }
}
