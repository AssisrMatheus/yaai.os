//! Check the temporary renderer advisory decision against Cargo's locked dependency paths.
//! spec: docs/repo/lint-rules.md#bindings
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// Cargo.lock source identity for the published crates.
const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// Audited reverse edges up to the two renderer roots, from the isolated all-target lock.
fn importers(release: &str) -> &[&str] {
    match release {
        "accesskit_atspi_common 0.19.1" | "atspi 0.29.0" => &["accesskit_unix 0.22.1"],
        "accesskit_unix 0.22.1" | "oo7 0.6.0" => &["gpui-pre-linux 0.3.14"],
        "ashpd 0.13.13" => &["gpui-pre-linux 0.3.14", "oo7 0.6.0"],
        "atspi-common 0.13.0" => &[
            "accesskit_atspi_common 0.19.1",
            "atspi 0.29.0",
            "atspi-proxies 0.13.0",
        ],
        "atspi-proxies 0.13.0" => &["atspi 0.29.0"],
        "chrono 0.4.45" => &["gpui-pre 0.3.14", "gpui-pre-scheduler 0.3.14"],
        "cosmic-text 0.19.0" => &["gpui-pre-wgpu 0.3.14"],
        "fontdb 0.23.0" => &["cosmic-text 0.19.0", "usvg 0.46.0"],
        "gpui-pre-linux 0.3.14"
        | "gpui-pre-macos 0.3.14"
        | "gpui-pre-web 0.3.14"
        | "gpui-pre-windows 0.3.14" => &["gpui-pre-platform 0.3.14"],
        "gpui-pre-scheduler 0.3.14" => &[
            "gpui-pre 0.3.14",
            "gpui-pre-macos 0.3.14",
            "gpui-pre-web 0.3.14",
            "gpui-pre-windows 0.3.14",
        ],
        "gpui-pre-wgpu 0.3.14" => &["gpui-pre-linux 0.3.14", "gpui-pre-web 0.3.14"],
        "resvg 0.46.0" => &["gpui-pre 0.3.14"],
        "rustybuzz 0.20.1" => &["usvg 0.46.0"],
        "ttf-parser 0.25.1" => &["fontdb 0.23.0", "gpui-pre 0.3.14", "rustybuzz 0.20.1"],
        "usvg 0.46.0" => &["gpui-pre 0.3.14", "resvg 0.46.0"],
        "zbus 5.19.0" => &[
            "accesskit_unix 0.22.1",
            "ashpd 0.13.13",
            "atspi-common 0.13.0",
            "atspi-proxies 0.13.0",
            "oo7 0.6.0",
        ],
        "zbus-lockstep 0.5.2" => &["atspi-common 0.13.0", "zbus-lockstep-macros 0.5.2"],
        "zbus-lockstep-macros 0.5.2" => &["atspi-common 0.13.0"],
        "zbus_macros 5.19.0" => &["oo7 0.6.0", "zbus 5.19.0"],
        "zbus_names 4.3.5" => &[
            "atspi-common 0.13.0",
            "zbus 5.19.0",
            "zbus_macros 5.19.0",
            "zbus_xml 5.2.1",
        ],
        "zbus_xml 5.2.1" => &["zbus-lockstep 0.5.2", "zbus-lockstep-macros 0.5.2"],
        "zvariant 5.15.1" => &[
            "accesskit_atspi_common 0.19.1",
            "atspi-common 0.13.0",
            "oo7 0.6.0",
            "zbus 5.19.0",
            "zbus-lockstep 0.5.2",
            "zbus-lockstep-macros 0.5.2",
            "zbus_macros 5.19.0",
            "zbus_names 4.3.5",
            "zbus_xml 5.2.1",
        ],
        "zvariant_derive 5.15.1" => &["zvariant 5.15.1"],
        _ => &[],
    }
}

/// The exact dependency snapshot checked by cargo-deny.
#[derive(Debug, Deserialize)]
pub(super) struct Lock {
    /// All resolved releases across targets.
    package: Vec<Package>,
}

/// A package identity and its outbound dependency edges in Cargo.lock.
#[derive(Debug, Deserialize)]
struct Package {
    /// Registry or workspace package name.
    name: String,
    /// Resolved package version.
    version: String,
    /// Cargo source identifier, absent for local packages.
    source: Option<String>,
    /// Cargo lockfile dependency identifiers.
    #[serde(default)]
    dependencies: Vec<String>,
}

impl Package {
    /// Cargo omits the version or source when the shorter dependency key is unambiguous.
    fn imports(&self, name: &str, version: &str) -> bool {
        self.dependencies.iter().any(|edge| {
            let mut parts = edge.split_whitespace();
            parts.next() == Some(name) && parts.next().is_none_or(|v| v == version)
        })
    }
}

impl Lock {
    /// Every importer must follow a reviewed edge. The table terminates at the two pins.
    fn audited_path(&self, release: &str, verified: &mut BTreeSet<String>) -> bool {
        if verified.contains(release) {
            return true;
        }
        let Some((name, version)) = release.split_once(' ') else {
            return false;
        };
        let mut matches = self
            .package
            .iter()
            .filter(|p| p.name == name && p.version == version);
        if matches.next().and_then(|p| p.source.as_deref()) != Some(REGISTRY)
            || matches.next().is_some()
        {
            return false;
        }
        if matches!(release, "gpui-pre 0.3.14" | "gpui-pre-platform 0.3.14") {
            return true;
        }
        let approved = importers(release);
        let mut parents = self
            .package
            .iter()
            .filter(|p| p.imports(name, version))
            .peekable();
        let valid = parents.peek().is_some()
            && parents.all(|p| {
                let parent = format!("{} {}", p.name, p.version);
                approved.contains(&parent.as_str()) && self.audited_path(&parent, verified)
            });
        if valid {
            let _ = verified.insert(release.to_owned());
        }
        valid
    }

    /// Only the six dated maintenance findings qualify. Unknown diagnostic shapes stay errors.
    pub(super) fn accepts(&self, fields: &Value, today: jiff::civil::Date) -> bool {
        if !(jiff::civil::date(2026, 12, 1)..=jiff::civil::date(2026, 12, 31)).contains(&today)
            || fields.get("code").and_then(Value::as_str) != Some("unmaintained")
            || fields
                .pointer("/advisory/informational")
                .and_then(Value::as_str)
                != Some("unmaintained")
        {
            return false;
        }
        let Some([graph]) = fields
            .get("graphs")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        else {
            return false;
        };
        let (Some(name), Some(version)) = (
            graph.pointer("/Krate/name").and_then(Value::as_str),
            graph.pointer("/Krate/version").and_then(Value::as_str),
        ) else {
            return false;
        };
        if fields.pointer("/advisory/package").and_then(Value::as_str) != Some(name) {
            return false;
        }
        let approved = match fields.pointer("/advisory/id").and_then(Value::as_str) {
            Some("RUSTSEC-2026-0543") => ("chrono", "0.4.45"),
            Some("RUSTSEC-2026-0206") => ("rustybuzz", "0.20.1"),
            Some("RUSTSEC-2026-0192") => ("ttf-parser", "0.25.1"),
            Some("RUSTSEC-2026-0371") => ("zbus_names", "4.3.5"),
            Some("RUSTSEC-2026-0370") => ("zvariant", "5.15.1"),
            Some("RUSTSEC-2026-0372") => ("zvariant_derive", "5.15.1"),
            _ => return false,
        };
        approved == (name, version)
            && self.audited_path(&format!("{name} {version}"), &mut BTreeSet::new())
    }
}

#[cfg(test)]
mod tests {
    //! Exercise the policy with locked package identities and cargo-deny diagnostics.
    use super::{Lock, Package, REGISTRY};
    use jiff::civil::date;
    use serde_json::{Value, json};

    /// A registry release and its resolved dependency keys.
    fn package(name: &str, version: &str, dependencies: &[&str]) -> Package {
        Package {
            name: name.to_owned(),
            version: version.to_owned(),
            dependencies: dependencies.iter().map(ToString::to_string).collect(),
            source: Some(REGISTRY.to_owned()),
        }
    }

    /// One reviewed path in the frozen graph.
    fn chrono_lock() -> Lock {
        Lock {
            package: vec![
                package("chrono", "0.4.45", &[]),
                package("gpui-pre-scheduler", "0.3.14", &["chrono 0.4.45"]),
                package("gpui-pre", "0.3.14", &["gpui-pre-scheduler"]),
            ],
        }
    }

    /// The fields supplied by the advisory diagnostic.
    fn diagnostic(code: &str, id: &str, version: &str) -> Value {
        json!({"code":code, "advisory":{"id":id,"package":"chrono","informational":"unmaintained"},
            "graphs":[{"Krate":{"name":"chrono","version":version}}]})
    }

    /// The approved finding expires at midnight UTC, and other findings remain blocking.
    #[test]
    fn only_approved_maintenance_id_and_version_through_december() {
        let lock = chrono_lock();
        let cutoff = date(2026, 12, 31);
        let finding = diagnostic("unmaintained", "RUSTSEC-2026-0543", "0.4.45");
        assert!(lock.accepts(&finding, cutoff));
        assert!(!lock.accepts(&finding, date(2026, 11, 30)));
        assert!(!lock.accepts(&finding, date(2027, 1, 1)));
        for denied in [
            diagnostic("vulnerability", "RUSTSEC-2026-0543", "0.4.45"),
            diagnostic("unmaintained", "RUSTSEC-2026-0370", "0.4.45"),
            diagnostic("unmaintained", "RUSTSEC-2026-0543", "0.4.46"),
            json!({}),
        ] {
            assert!(!lock.accepts(&denied, cutoff));
        }
    }

    /// Adding an importer at any level, changing its release, or shadowing a registry crate fails.
    #[test]
    fn every_importer_must_lead_back_to_the_audited_registry_roots() {
        let finding = diagnostic("unmaintained", "RUSTSEC-2026-0543", "0.4.45");
        for unexpected in [
            package("unrelated", "1.0.0", &["chrono"]),
            package("unrelated", "1.0.0", &["gpui-pre-scheduler"]),
            package("gpui-pre-scheduler", "0.3.15", &["chrono"]),
            Package {
                source: None,
                ..package("gpui-pre", "0.3.14", &[])
            },
        ] {
            let mut lock = chrono_lock();
            lock.package.push(unexpected);
            assert!(!lock.accepts(&finding, date(2026, 12, 1)));
        }
        assert!(
            !Lock {
                package: vec![package("chrono", "0.4.45", &[])]
            }
            .accepts(&finding, date(2026, 12, 1))
        );
    }
}
