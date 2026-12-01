//! Validate the executable gallery's mode, variation and state inventory.
//! spec: docs/specs/architecture-checks.spec.md#component-inventory
use std::collections::BTreeSet;
use syn::{
    Expr, File, ImplItem, Item,
    visit::{self, Visit},
};

/// Whether the component declares this variant, state or selection axis.
#[must_use]
pub fn declares(file: &File, axis: &str) -> bool {
    file.items
        .iter()
        .any(|item| matches!(item,Item::Enum(value) if value.ident == axis))
}

/// Verify that each variant has exactly one entry in its type's ALL table.
#[must_use]
pub fn exhaustive(file: &File, axis: &str) -> bool {
    let members = file.items.iter().find_map(|item| {
        let Item::Enum(def) = item else { return None };
        (def.ident == axis).then(|| {
            def.variants
                .iter()
                .map(|v| v.ident.to_string())
                .collect::<BTreeSet<_>>()
        })
    });
    let entries = file.items.iter().find_map(|item| {
        let Item::Impl(def) = item else { return None };
        let syn::Type::Path(ty) = &*def.self_ty else {
            return None;
        };
        if !ty.path.is_ident(axis) {
            return None;
        }
        def.items.iter().find_map(|member| {
            let ImplItem::Const(c) = member else {
                return None;
            };
            if c.ident != "ALL" {
                return None;
            }
            let Expr::Array(array) = &c.expr else {
                return None;
            };
            let names: Option<Vec<_>> = array
                .elems
                .iter()
                .map(|el| {
                    let Expr::Path(p) = el else { return None };
                    p.path.segments.last().map(|last| last.ident.to_string())
                })
                .collect();
            names
        })
    });
    members.zip(entries).is_some_and(|(expected, actual)| {
        !expected.is_empty()
            && expected.len() == actual.len()
            && actual.into_iter().collect::<BTreeSet<_>>() == expected
    })
}

/// Check the actual cases iterator for the four nested axes of this component package.
#[must_use]
pub fn registered(gallery: &File, owner: &str, required: &[&str]) -> bool {
    let mut visitor = Axes {
        owner,
        seen: BTreeSet::new(),
    };
    for item in &gallery.items {
        if let Item::Fn(function) = item
            && function.sig.ident == "cases"
        {
            visitor.visit_block(&function.block);
        }
    }
    required.iter().all(|axis| visitor.seen.contains(*axis))
}

/// Collect fully qualified axis paths from the executable case builder.
struct Axes<'a> {
    /// Component import alias.
    owner: &'a str,
    /// Axes actually referenced.
    seen: BTreeSet<String>,
}
impl<'ast> Visit<'ast> for Axes<'_> {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        let parts = path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>();
        if let [owner, axis, all] = parts.as_slice()
            && owner == self.owner
            && all == "ALL"
        {
            let _ = self.seen.insert(axis.clone());
        }
        visit::visit_path(self, path);
    }
}

/// Discover typed component projections through their result, independent of the function name.
#[must_use]
pub fn projections(file: &File) -> Vec<String> {
    let styled = file
        .items
        .iter()
        .filter_map(|item| {
            let Item::Struct(value) = item else {
                return None;
            };
            let mut visitor = Appearance(false);
            for field in &value.fields {
                visitor.visit_type(&field.ty);
            }
            visitor.0.then(|| value.ident.to_string())
        })
        .collect::<BTreeSet<_>>();
    file.items
        .iter()
        .filter_map(|item| {
            let Item::Fn(f) = item else { return None };
            if !matches!(f.vis, syn::Visibility::Public(_)) {
                return None;
            }
            let syn::ReturnType::Type(_, ty) = &f.sig.output else {
                return None;
            };
            let syn::Type::Path(ty) = ty.as_ref() else {
                return None;
            };
            ty.path
                .segments
                .last()
                .filter(|s| styled.contains(&s.ident.to_string()))
                .map(|_| f.sig.ident.to_string())
        })
        .collect()
}

/// Identify a field carrying a typed theme appearance.
struct Appearance(bool);
impl<'ast> Visit<'ast> for Appearance {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.0 |= path
            .segments
            .iter()
            .any(|s| matches!(s.ident.to_string().as_str(), "Semantic" | "Knob" | "Pair"));
        visit::visit_path(self, path);
    }
}

/// Whether executable gallery code actually calls this projection through the owning theme import.
#[must_use]
pub fn renders(file: &File, owner: &str, projection: &str) -> bool {
    let mut visitor = RenderCall {
        owner,
        projection,
        found: false,
    };
    visitor.visit_file(file);
    visitor.found
}

/// Match the gallery's call in production code; an example in a comment does not count.
struct RenderCall<'a> {
    /// Owning theme import.
    owner: &'a str,
    /// Public function that produces the component's typed projection.
    projection: &'a str,
    /// Whether an executable call has been seen.
    found: bool,
}
impl<'ast> Visit<'ast> for RenderCall<'_> {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !item.attrs.iter().any(|attr| {
            attr.path().is_ident("cfg")
                && attr
                    .parse_args::<syn::Ident>()
                    .is_ok_and(|cond| cond == "test")
        }) {
            visit::visit_item_mod(self, item);
        }
    }
    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Expr::Path(path) = call.func.as_ref() {
            self.found |= path
                .path
                .segments
                .first()
                .is_some_and(|s| s.ident == self.owner)
                && path
                    .path
                    .segments
                    .last()
                    .is_some_and(|s| s.ident == self.projection);
        }
        visit::visit_expr_call(self, call);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Adding a theme projection requires a real gallery rendering call, not a comment.
    #[test]
    fn a_second_component_requires_its_own_gallery_use() {
        let source = syn::parse_file(
            "pub struct Choice { fill: Semantic<Colour> } pub fn make_choice()->Choice { todo!() }",
        );
        assert_eq!(
            source.map(|f| projections(&f)).ok(),
            Some(vec!["make_choice".to_owned()])
        );
        for (src, expected) in [
            ("// demo::make_choice();", false),
            ("fn examples(){demo::make_choice();}", true),
        ] {
            assert_eq!(
                syn::parse_file(src)
                    .ok()
                    .map(|f| renders(&f, "demo", "make_choice")),
                Some(expected)
            );
        }
    }

    /// Removing the gallery registration or a state from the declared table must fail.
    #[test]
    fn omitted_state_and_missing_gallery_fail() {
        let parsed = syn::parse_file(
            "enum State { Ready, Pending } impl State { const ALL: [Self;1]=[Self::Ready]; } fn cases(){ demo::State::ALL; }",
        );
        assert_eq!(
            parsed
                .map(|file| (
                    exhaustive(&file, "State"),
                    registered(&file, "demo", &["Mode", "State"])
                ))
                .ok(),
            Some((false, false))
        );
    }
}
