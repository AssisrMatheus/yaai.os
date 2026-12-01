//! Directed dependency policy for shipped crates.
//! spec: docs/specs/architecture-checks.spec.md#layer-graph
use std::collections::{BTreeMap, BTreeSet};

/// Dependencies keyed by workspace directory, with external crates named by package.
pub type Graph = BTreeMap<String, BTreeSet<String>>;

/// Renderer-independent product code with an audited dependency closure.
#[must_use]
pub fn pure(name: &str) -> bool {
    matches!(
        name,
        "tea"
            | "ui-kernel"
            | "ui-behaviours"
            | "ui-primitives"
            | "token-kit"
            | "core"
            | "library-control"
            | "sample-library"
    ) || theme(name).is_some()
        || screen(name)
}

/// Workspace implementing a logical screen.
#[must_use]
pub fn screen(name: &str) -> bool {
    name == "sample-library" || name.starts_with("screen-") || name.ends_with("-screen")
}

/// Name of the owning theme, including its component package.
#[must_use]
pub fn theme(name: &str) -> Option<&str> {
    name.strip_prefix("theme-")
        .or_else(|| name.strip_suffix("-components"))
}

/// Packages declaring business services, data ports, or external implementations.
fn business(name: &str) -> bool {
    matches!(name, "services" | "repositories" | "player")
        || name.starts_with("adapter-")
        || name.starts_with("repository-")
}

/// A reachable forbidden dependency. The chain records why it is reachable.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    /// Rule-bound stable diagnostic key.
    pub lint: &'static str,
    /// Chain from the consumer through the offending dependency.
    pub chain: Vec<String>,
}

/// Report role violations for every reachable edge, including indirect imports.
#[must_use]
pub fn violations(graph: &Graph, from: &str) -> Vec<Violation> {
    let mut findings = Vec::new();
    let mut pending = vec![vec![from.to_owned()]];
    let mut visited = BTreeSet::new();
    while let Some(chain) = pending.pop() {
        let Some(last) = chain.last() else { continue };
        if !visited.insert(last.clone()) {
            continue;
        }
        for dep in graph.get(last).into_iter().flatten() {
            let mut next = chain.clone();
            next.push(dep.clone());
            let rules = edges(from, last == from, dep);
            for lint in rules {
                findings.push(Violation {
                    lint,
                    chain: next.clone(),
                });
            }
            if graph.contains_key(dep) {
                pending.push(next);
            }
        }
    }
    findings.sort();
    findings
}

/// Apply the consumer's constraints to one reachable package.
fn edges(from: &str, direct: bool, dep: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    let source = from.starts_with("plugin-");
    let dependency_theme = theme(dep);
    if pure(from) && !pure(dep) && !matches!(dep, "audited:semver" | "audited:thiserror") {
        out.push("yaai::pure-dependency");
    }
    if direct && from == "tea"
        || direct && from == "core" && !matches!(dep, "audited:semver" | "audited:thiserror")
    {
        out.push("yaai::pure-dependency");
    }
    if matches!(from, "ui-kernel" | "ui-behaviours" | "ui-primitives")
        && !matches!(dep, "ui-kernel" | "ui-behaviours")
    {
        out.push("yaai::behaviour-dependency");
    }
    if direct && screen(from) && matches!(dep, "ui-primitives" | "ui-kernel" | "ui-behaviours") {
        out.push("yaai::screen-dependency");
    }
    if dep.starts_with("app:")
        || (from == "sample-library" && dependency_theme.is_some())
        || (source && (dependency_theme.is_some() || dep == "ui-primitives" || dep == "token-kit"))
        || theme(from)
            .zip(dependency_theme)
            .is_some_and(|(owner, target)| owner != target)
        || (business(from)
            && (pure(dep) && dep != "core"
                || dep == "ui-gpui"
                || dep
                    .strip_prefix("external:")
                    .is_some_and(|name| name.starts_with("gpui"))
                || dep == "command-runner"))
        || (from == "services"
            && (dep.starts_with("adapter-")
                || dep.starts_with("repository-")
                || matches!(
                    dep,
                    "external:rusqlite" | "external:diesel" | "external:sqlx" | "external:reqwest"
                )))
    {
        out.push("yaai::layer-dependency");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Indirect dependencies cannot smuggle external effects or another theme into a package.
    #[test]
    fn dependency_closure_preserves_theme_and_ui_boundaries() {
        let graph: Graph = [
            ("sample-library", vec!["library-control"]),
            ("library-control", vec!["ui-primitives"]),
            ("ui-primitives", vec!["tokio"]),
            ("theme-a", vec!["bridge"]),
            ("bridge", vec!["theme-b"]),
            ("plugin-x", vec!["theme-a"]),
        ]
        .into_iter()
        .map(|(name, deps)| (name.into(), deps.into_iter().map(str::to_owned).collect()))
        .collect();
        assert!(
            violations(&graph, "sample-library")
                .iter()
                .any(|v| v.lint == "yaai::pure-dependency")
        );
        assert!(
            violations(&graph, "sample-library")
                .iter()
                .all(|v| v.lint != "yaai::screen-dependency")
        );
        for name in ["theme-a", "plugin-x"] {
            assert!(
                violations(&graph, name)
                    .iter()
                    .any(|v| v.lint == "yaai::layer-dependency")
            );
        }
        assert!(edges("app:one", true, "app:two").contains(&"yaai::layer-dependency"));
        assert!(edges("ui-kernel", true, "ui-gpui").contains(&"yaai::behaviour-dependency"));
        assert!(
            edges("sample-library", true, "ui-primitives").contains(&"yaai::screen-dependency")
        );
    }
}
