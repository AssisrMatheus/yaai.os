//! Trusted types for the version-one plugin manifest.
//! spec: docs/specs/plugin-registry.spec.md#rules
use alloc::{collections::BTreeMap, string::String, vec::Vec};
use core::{fmt, str::FromStr};
pub use semver::{Version, VersionReq};
use thiserror::Error;

/// Invalid identifier at the manifest boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("use lowercase ASCII kebab-case, starting with a letter")]
pub struct InvalidId;

/// One local contribution name or catalogue key, scoped to its owning plugin.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalId(String);

impl FromStr for LocalId {
    type Err = InvalidId;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let valid = value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && value.split('-').all(|word| {
                !word.is_empty()
                    && word
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            });
        valid.then(|| Self(value.into())).ok_or(InvalidId)
    }
}

impl fmt::Display for LocalId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// An identity in the shared installation namespace for plugins and themes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BundleId(LocalId);

impl FromStr for BundleId {
    type Err = InvalidId;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value.parse().map(Self)
    }
}

impl fmt::Display for BundleId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Capability families understood by this core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    /// A grouping a theme may expose.
    Category,
    /// A user-adjustable setting.
    Setting,
    /// A logical hosted screen.
    Screen,
}

/// Content of a contribution before a theme chooses its presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContributionKind {
    /// A place for a theme to group entries.
    Category,
    /// A setting within a local category.
    Setting {
        /// ID of the owning category contribution.
        category: LocalId,
    },
    /// A logical screen descriptor.
    Screen {
        /// ID of the category that exposes this screen.
        category: LocalId,
    },
}

impl ContributionKind {
    /// Capability family required for this contribution.
    #[must_use]
    pub const fn family(&self) -> Capability {
        match self {
            Self::Category => Capability::Category,
            Self::Setting { .. } => Capability::Setting,
            Self::Screen { .. } => Capability::Screen,
        }
    }
}

/// An entry visible to themes while its plugin is enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    /// Name scoped to this plugin; also identifies its catalogue label.
    pub id: LocalId,
    /// Logical contract exposed to themes.
    pub kind: ContributionKind,
}

/// Executable role supplied by the bundled release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleKind {
    /// Registers contributions.
    Plugin,
    /// Owns a UI program selected at composition time.
    Theme,
}

/// Bundle-supplied declarative inventory for one release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Major of the manifest format.
    pub format: u16,
    /// Identity unique across bundled plugins and themes.
    pub id: BundleId,
    /// Role provided by this release.
    pub kind: BundleKind,
    /// Semantic version of the bundled release.
    pub version: Version,
    /// Required releases of other plugins.
    pub dependencies: BTreeMap<BundleId, VersionReq>,
    /// Protocol major per advertised family.
    pub capabilities: BTreeMap<Capability, u16>,
    /// Names local to this plugin, each belonging to one family.
    pub contributions: Vec<Contribution>,
}

impl Manifest {
    /// Create a version-one manifest with no requirements or contributions.
    #[must_use]
    pub fn new(id: BundleId, version: Version) -> Self {
        Self {
            format: 1,
            kind: BundleKind::Plugin,
            id,
            version,
            dependencies: BTreeMap::new(),
            capabilities: BTreeMap::new(),
            contributions: Vec::new(),
        }
    }

    /// Create a theme release using the same format and dependency protocol as plugins.
    #[must_use]
    pub fn theme(id: BundleId, version: Version) -> Self {
        Self {
            kind: BundleKind::Theme,
            ..Self::new(id, version)
        }
    }
}
