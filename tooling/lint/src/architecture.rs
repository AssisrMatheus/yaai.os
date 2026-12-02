//! Connect architecture checks to repository inputs and rule diagnostics.
//! spec: docs/specs/architecture-checks.spec.md#layer-graph
use super::{Catalog, Failure, Finding, repository::report};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use yaai_lints::architecture::{graph, inventory, privacy, source};

/// Custom checks with repository-specific semantics not covered by Clippy or oxlint.
pub(super) const DIAGNOSTICS: &[&str] = &[
    "pure-dependency",
    "pure-source",
    "behaviour-dependency",
    "layer-dependency",
    "screen-dependency",
    "component-gallery",
    "raw-visual",
    "visible-copy",
    "control-input",
];

/// Cargo manifest resolution after aliases, inheritance, optional flags and target conditions.
#[derive(Deserialize)]
struct Metadata {
    /// Workspace members from cargo metadata --no-deps.
    packages: Vec<Package>,
}
/// A resolved workspace package.
#[derive(Deserialize)]
struct Package {
    /// Manifest parent identifies the product role.
    manifest_path: PathBuf,
    /// Normal, build and dev dependencies.
    dependencies: Vec<Dependency>,
}
/// A resolved dependency reference.
#[derive(Deserialize)]
struct Dependency {
    /// Upstream package, independent of any import alias.
    name: String,
    /// Dev dependencies are absent from shipped code.
    kind: Option<String>,
    /// Registry or git origin for a non-path dependency.
    source: Option<String>,
    /// Whether Cargo enables the dependency's default feature set.
    uses_default_features: bool,
    /// Explicit features on the dependency declaration.
    features: Vec<String>,
    /// Workspace-local canonical root if a path dependency.
    path: Option<PathBuf>,
}

/// Distinguish installed application roots from reusable packages even when their basenames match.
fn product_role(dir: &Path, packages: &Path, apps: &Path) -> Option<String> {
    let name = dir.file_name()?.to_str()?;
    if dir.parent() == Some(packages) {
        Some(name.to_owned())
    } else if dir.parent() == Some(apps) {
        Some(format!("app:{name}"))
    } else {
        None
    }
}

/// Resolve the graph against Cargo itself rather than reparsing target and workspace semantics.
fn manifest_graph() -> Result<graph::Graph, Failure> {
    let output = Command::new("cargo")
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .output()?;
    if !output.status.success() {
        return Err(super::details(&output).into());
    }
    let data: Metadata = serde_json::from_slice(&output.stdout)?;
    let packages = fs::canonicalize("packages")?;
    let apps = fs::canonicalize("apps")?;
    let mut graph = graph::Graph::new();
    for package in data.packages {
        let Some(dir) = package.manifest_path.parent() else {
            continue;
        };
        let Some(name) = product_role(dir, &packages, &apps) else {
            continue;
        };
        let deps = package
            .dependencies
            .into_iter()
            .filter(|d| d.kind.as_deref() != Some("dev"))
            .map(|d| {
                if let Some(local) = d
                    .path
                    .as_deref()
                    .and_then(|dir| product_role(dir, &packages, &apps))
                {
                    local
                } else if d.source.as_deref()
                    == Some("registry+https://github.com/rust-lang/crates.io-index")
                    && matches!(d.name.as_str(), "semver" | "thiserror")
                    && !d.uses_default_features
                    && d.features.is_empty()
                {
                    format!("audited:{}", d.name)
                } else {
                    format!("external:{}", d.name)
                }
            })
            .collect();
        let _ = graph.insert(name, deps);
    }
    Ok(graph)
}

/// Enforce product roles when a manifest is checked.
fn graph_checks(catalog: &Catalog, out: &mut Vec<Finding>) -> Result<(), Failure> {
    let graph = manifest_graph()?;
    for name in graph.keys() {
        let manifest = name
            .strip_prefix("app:")
            .map_or_else(
                || Path::new("packages").join(name),
                |app| Path::new("apps").join(app),
            )
            .join("Cargo.toml");
        for error in graph::violations(&graph, name) {
            report(
                out,
                catalog,
                &manifest,
                1,
                error.lint,
                &format!(
                    "Forbidden dependency path {}. Inject the permitted port or move code to the owning layer.",
                    error.chain.join(" -> ")
                ),
            );
        }
    }
    Ok(())
}

/// Check that the component source cites a component page which covers its real package.
fn component_document(workspace: &Path, root: &Path, source: &str) -> bool {
    source
        .lines()
        .filter_map(|line| line.split_once("spec: ").map(|(_, tail)| tail))
        .filter_map(|tail| tail.split(['#', ' ']).next())
        .filter(|doc| {
            doc.starts_with("docs/components/")
                && doc.ends_with(".component.md")
                && !doc.contains("_template")
                && !doc.contains("..")
        })
        .any(|doc| {
            fs::read_to_string(workspace.join(doc))
                .ok()
                .and_then(|text| {
                    text.split_once("## Covers").map(|(_, tail)| {
                        tail.lines()
                            .take_while(|line| !line.starts_with("## "))
                            .any(|line| line.trim() == format!("- `{}/`", root.display()))
                    })
                })
                .unwrap_or(false)
        })
}

/// Check the actual gallery paths, axes and reciprocal docs of each component package.
fn gallery_checks(catalog: &Catalog, out: &mut Vec<Finding>) -> Result<(), Failure> {
    let gallery_path = Path::new("tooling/gallery/src/lib.rs");
    let gallery = fs::read_to_string(gallery_path)
        .ok()
        .map(|src| yaai_lints::parse(&src))
        .transpose()?;
    for entry in fs::read_dir("packages")? {
        let root = entry?.path();
        let Some(owner) = root
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix("-components"))
        else {
            continue;
        };
        let path = root.join("src/lib.rs");
        let content = fs::read_to_string(&path)?;
        let syntax = yaai_lints::parse(&content)?;
        let theme = Path::new("packages")
            .join(format!("theme-{owner}"))
            .join("src/semantics.rs");
        let modes = fs::read_to_string(theme)
            .ok()
            .map(|src| yaai_lints::parse(&src))
            .transpose()?;
        let mut documented = true;
        let mut represented = false;
        let src = root.join("src");
        for file in super::repository::files(&[
            "ls-files",
            "-co",
            "--exclude-standard",
            "-z",
            "--",
            src.to_str().ok_or("invalid component source path")?,
        ])? {
            if !file.is_file() || file.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = fs::read_to_string(&file)?;
            let unit = yaai_lints::parse(&text)?;
            for projection in inventory::projections(&unit) {
                represented = true;
                documented &= component_document(Path::new("."), &root, &text)
                    && gallery
                        .as_ref()
                        .is_some_and(|g| inventory::renders(g, owner, &projection));
            }
        }
        let mut required = vec!["Mode"];
        let mut axes = true;
        for axis in ["Variant", "State", "Selection"] {
            if inventory::declares(&syntax, axis) {
                required.push(axis);
                axes &= inventory::exhaustive(&syntax, axis);
            }
        }
        let registered = gallery
            .as_ref()
            .is_some_and(|g| inventory::registered(g, owner, &required))
            && modes
                .as_ref()
                .is_some_and(|m| inventory::exhaustive(m, "Mode"));
        if !(documented && represented && axes && registered) {
            report(
                out,
                catalog,
                &path,
                1,
                "yaai::component-gallery",
                "Provide a cited component document covering this package and a gallery entry enumerating all variants, states, selections and modes.",
            );
        }
    }
    Ok(())
}

/// Select cross-file gates using the original scope (empty means whole checkout).
pub(super) fn check(
    paths: &[PathBuf],
    catalog: &Catalog,
    out: &mut Vec<Finding>,
) -> Result<(), Failure> {
    if paths.is_empty()
        || paths
            .iter()
            .any(|p| p.ends_with("Cargo.toml") || p.ends_with("Cargo.lock"))
    {
        graph_checks(catalog, out)?;
    }
    if paths.is_empty()
        || paths.iter().any(|p| {
            p.starts_with("docs/components")
                || p.starts_with("tooling/gallery")
                || p.starts_with("packages")
                    && p.extension().is_some_and(|s| s == "rs" || s == "toml")
        })
    {
        gallery_checks(catalog, out)?;
    }
    Ok(())
}

/// A selected production Rust file's checks, sharing the parsed syntax with other policies.
pub(super) fn rust(
    path: &Path,
    syntax: &yaai_lints::SyntaxFile,
    catalog: &Catalog,
    out: &mut Vec<Finding>,
) {
    let mut parts = path.iter();
    if parts.next().is_none_or(|p| p != "packages") {
        return;
    }
    let Some(name) = parts.next().and_then(|s| s.to_str()) else {
        return;
    };
    if parts.next().is_none_or(|s| s != "src") {
        return;
    }
    let surface = if graph::screen(name) || name.ends_with("-components") {
        source::Surface::Presentation
    } else if graph::pure(name) {
        source::Surface::Pure
    } else if name.starts_with("plugin-") {
        source::Surface::Plugin
    } else if name == "ui-gpui" && parts.as_path() == Path::new("host.rs") {
        source::Surface::Host
    } else if name == "ui-gpui" && parts.as_path() == Path::new("control.rs") {
        source::Surface::NativeControl
    } else if name == "ui-gpui" {
        source::Surface::Renderer
    } else {
        return;
    };
    for issue in source::issues(syntax, surface, parts.as_path() == Path::new("lib.rs")) {
        let remedy = match issue.lint {
            "yaai::pure-source" => {
                "Keep pure Rust no_std. Move ambient resources, clocks, I/O and foreign calls to the runner or adapter."
            }
            "yaai::control-input" if matches!(surface, source::Surface::Renderer) => {
                "Use the shared native control binding for role, cursor and activation."
            }
            "yaai::raw-visual" => "Resolve appearance through a theme semantic token.",
            "yaai::visible-copy" => "Replace user-visible copy with a typed catalogue message.",
            _ => "Use a renderer-free behaviour and forward its typed proposal.",
        };
        report(out, catalog, path, issue.line, issue.lint, remedy);
    }
}

/// Scan authored text without printing protected content. Binary inputs and symlinks are excluded.
pub(super) fn private(path: &Path, out: &mut Vec<Finding>) -> Result<(), Failure> {
    if path.starts_with("vendor") {
        return Ok(());
    }
    let matched = privacy::first_line(&path.to_string_lossy());
    let line = if matched.is_some() {
        Some(1)
    } else if path.is_symlink() {
        privacy::first_line(&fs::read_link(path)?.to_string_lossy())
    } else {
        let bytes = fs::read(path)?;
        std::str::from_utf8(&bytes)
            .ok()
            .and_then(privacy::first_line)
    };
    record_private(path, line, out);
    Ok(())
}

/// Scan the proposed message itself, even when Git supplied a symbolic link to it.
pub(super) fn commit_message(path: &Path, out: &mut Vec<Finding>) -> Result<(), Failure> {
    record_private(path, privacy::first_line(&fs::read_to_string(path)?), out);
    Ok(())
}

/// Preserve the location without including sensitive message text.
fn record_private(path: &Path, line: Option<usize>, out: &mut Vec<Finding>) {
    if let Some(line) = line {
        out.push(Finding {
            path: path.display().to_string(),
            line: u64::try_from(line).unwrap_or(u64::MAX),
            lint: "yaai::private-source".into(),
            message: "Remove the protected source identifier from project text.".into(),
            rules: vec!["docs/invariants/docs.invariants.md#INV-DOCS-006".into()],
        });
    }
}

#[cfg(test)]
mod tests {
    //! Check reciprocal source and document registration on a real temporary filesystem.
    use super::component_document;
    use std::{fs, path::Path};

    /// A cited document must actually exist and cover the emitting component.
    #[test]
    fn missing_component_document_fails_the_inventory() {
        let fixture = tempfile::tempdir().map(|dir| {
            let root = dir.path();
            let component = Path::new("packages/demo-components");
            let source = "//! spec: docs/components/example.component.md#api";
            assert!(!component_document(root, component, source));
            assert!(fs::create_dir_all(root.join("docs/components")).is_ok());
            let page = root.join("docs/components/example.component.md");
            assert!(fs::write(&page, "## Covers\n- `packages/sibling-components/`\n").is_ok());
            assert!(!component_document(root, component, source));
            assert!(fs::write(&page, "## Covers\n- `packages/demo-components/`\n").is_ok());
            assert!(component_document(root, component, source));
        });
        assert_eq!(fixture.map_err(|e| e.kind()), Ok(()));
    }
}
