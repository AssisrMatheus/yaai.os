//! Validate manifests before publishing a dependency-ordered batch.
//! spec: docs/specs/plugin-registry.spec.md#rules
use crate::{BundleId, BundleKind, Capability, Contribution, ContributionKind, LocalId, Manifest};
use alloc::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    vec::Vec,
};
use thiserror::Error;

/// A registration or activation failure. Installed state is unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RegistrationError {
    /// The registry already has this ID or the batch repeats it.
    #[error("duplicate bundle {0}")]
    DuplicatePlugin(BundleId),
    /// The registry does not understand the manifest format.
    #[error("unsupported manifest format {0}")]
    UnsupportedManifest(u16),
    /// A capability's protocol differs from the host's.
    #[error("unsupported {0:?} protocol major {1}")]
    UnsupportedCapability(Capability, u16),
    /// A contribution requires a family the plugin never advertised.
    #[error("missing declaration for {0:?}")]
    UndeclaredCapability(Capability),
    /// Two contributions use the same local identity.
    #[error("duplicate contribution {0}")]
    DuplicateContribution(LocalId),
    /// A setting or screen points to an absent or non-category contribution.
    #[error("category not found: {0}")]
    MissingCategory(LocalId),
    /// The selected bundle lacks a dependency.
    #[error("missing dependency {0}")]
    MissingDependency(BundleId),
    /// Only plugins may publish contributions and capability families.
    #[error("theme {0} declares plugin capabilities or contributions")]
    ThemeContributions(BundleId),
    /// Both bundle kinds may depend only on plugins.
    #[error("a theme cannot be a dependency: {0}")]
    ThemeDependency(BundleId),
    /// The selected release fails the plugin's version requirement.
    #[error("incompatible dependency {0}")]
    IncompatibleDependency(BundleId),
    /// No remaining plugin can load before its dependencies.
    #[error("dependency cycle in remaining plugins: {0:?}")]
    DependencyCycle(Vec<BundleId>),
    /// An enable/disable request names no registered plugin.
    #[error("unknown bundle {0}")]
    UnknownPlugin(BundleId),
    /// The selected ID has no bundled theme program.
    #[error("unknown bundled theme {0}")]
    UnknownTheme(BundleId),
    /// Every registered theme has been disabled.
    #[error("no bundled theme is enabled")]
    NoEnabledTheme,
    /// A required plugin is currently disabled.
    #[error("enable dependency {0} first")]
    DisabledDependency(BundleId),
    /// An enabled plugin depends on the requested plugin.
    #[error("disable dependent {0} first")]
    ActiveDependent(BundleId),
}

/// Supported format and capability major for the first manifest.
const FORMAT_ONE: u16 = 1;

/// Committed releases in a stable dependency order and their runtime state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    /// All registered manifests, including disabled releases.
    bundles: BTreeMap<BundleId, Manifest>,
    /// Dependency-first order for published manifests.
    order: Vec<BundleId>,
    /// Plugins hidden by a runtime disable transition.
    disabled: BTreeSet<BundleId>,
}

impl Registry {
    /// Register a batch in one publication step, enabling every new plugin.
    ///
    /// # Errors
    /// Returns the first invalid declaration, dependency or cycle. The registry stays intact.
    pub fn register(
        &mut self,
        manifests: impl IntoIterator<Item = Manifest>,
    ) -> Result<(), RegistrationError> {
        let mut pending = BTreeMap::new();
        for manifest in manifests {
            validate(&manifest)?;
            if self.bundles.contains_key(&manifest.id) {
                return Err(RegistrationError::DuplicatePlugin(manifest.id));
            }
            match pending.entry(manifest.id.clone()) {
                Entry::Occupied(entry) => {
                    return Err(RegistrationError::DuplicatePlugin(entry.key().clone()));
                }
                Entry::Vacant(entry) => {
                    let _ = entry.insert(manifest);
                }
            }
        }
        for manifest in pending.values() {
            for (id, requirement) in &manifest.dependencies {
                let dependency = pending
                    .get(id)
                    .or_else(|| self.bundles.get(id))
                    .ok_or_else(|| RegistrationError::MissingDependency(id.clone()))?;
                if dependency.kind == BundleKind::Theme {
                    return Err(RegistrationError::ThemeDependency(id.clone()));
                }
                if !requirement.matches(&dependency.version) {
                    return Err(RegistrationError::IncompatibleDependency(id.clone()));
                }
                self.require_enabled(id)?;
            }
        }
        let order = dependency_order(&pending)?;
        self.bundles.append(&mut pending);
        self.order.extend(order);
        Ok(())
    }

    /// Hide one plugin and its contributions, or restore them in their original order.
    ///
    /// # Errors
    /// Returns the unresolved dependency or unknown plugin. On failure no entries change.
    pub fn set_enabled(&mut self, id: &BundleId, enabled: bool) -> Result<(), RegistrationError> {
        let manifest = self
            .bundles
            .get(id)
            .ok_or_else(|| RegistrationError::UnknownPlugin(id.clone()))?;
        if enabled {
            for dependency in manifest.dependencies.keys() {
                self.require_enabled(dependency)?;
            }
            let _ = self.disabled.remove(id);
        } else {
            if let Some(dependent) = self
                .active()
                .find(|plugin| plugin.dependencies.contains_key(id))
            {
                return Err(RegistrationError::ActiveDependent(dependent.id.clone()));
            }
            let _ = self.disabled.insert(id.clone());
        }
        Ok(())
    }

    /// Enabled manifests in dependency order for the composition root.
    pub fn active(&self) -> impl Iterator<Item = &Manifest> {
        self.order
            .iter()
            .filter(|id| !self.disabled.contains(*id))
            .filter_map(|id| self.bundles.get(id))
    }

    /// Resolve a known preferred theme, falling back to the first enabled theme in ID order.
    ///
    /// # Errors
    /// Returns an error for an unknown theme or if all bundled themes are disabled.
    pub fn select_theme(&self, preferred: &BundleId) -> Result<&Manifest, RegistrationError> {
        let requested = self
            .bundles
            .get(preferred)
            .filter(|entry| entry.kind == BundleKind::Theme)
            .ok_or_else(|| RegistrationError::UnknownTheme(preferred.clone()))?;
        if !self.disabled.contains(preferred) {
            return Ok(requested);
        }
        self.bundles
            .values()
            .find(|entry| entry.kind == BundleKind::Theme && !self.disabled.contains(&entry.id))
            .ok_or(RegistrationError::NoEnabledTheme)
    }

    /// Discover visible contributions of a capability family with their namespace.
    pub fn contributions(
        &self,
        family: Capability,
    ) -> impl Iterator<Item = (&BundleId, &Contribution)> {
        self.active().flat_map(move |manifest| {
            manifest
                .contributions
                .iter()
                .filter(move |entry| entry.kind.family() == family)
                .map(|entry| (&manifest.id, entry))
        })
    }

    /// Require a dependency to be active once the batch is published.
    fn require_enabled(&self, dependency: &BundleId) -> Result<(), RegistrationError> {
        if self.disabled.contains(dependency) {
            Err(RegistrationError::DisabledDependency(dependency.clone()))
        } else {
            Ok(())
        }
    }
}

/// Validate capability declarations and all local references before resolving dependencies.
fn validate(manifest: &Manifest) -> Result<(), RegistrationError> {
    if manifest.format != FORMAT_ONE {
        return Err(RegistrationError::UnsupportedManifest(manifest.format));
    }
    if manifest.kind == BundleKind::Theme
        && !(manifest.capabilities.is_empty() && manifest.contributions.is_empty())
    {
        return Err(RegistrationError::ThemeContributions(manifest.id.clone()));
    }
    for (&family, &major) in &manifest.capabilities {
        if major != FORMAT_ONE {
            return Err(RegistrationError::UnsupportedCapability(family, major));
        }
    }
    let mut names = BTreeMap::new();
    for entry in &manifest.contributions {
        let family = entry.kind.family();
        if !manifest.capabilities.contains_key(&family) {
            return Err(RegistrationError::UndeclaredCapability(family));
        }
        if names.insert(&entry.id, family).is_some() {
            return Err(RegistrationError::DuplicateContribution(entry.id.clone()));
        }
    }
    for entry in &manifest.contributions {
        match &entry.kind {
            ContributionKind::Category => {}
            ContributionKind::Screen { category } | ContributionKind::Setting { category } => {
                if names.get(category) != Some(&Capability::Category) {
                    return Err(RegistrationError::MissingCategory(category.clone()));
                }
            }
        }
    }
    Ok(())
}

/// Choose the least eligible ID at each step. Dependencies outside the batch are already installed.
fn dependency_order(
    pending: &BTreeMap<BundleId, Manifest>,
) -> Result<Vec<BundleId>, RegistrationError> {
    let mut remaining: BTreeSet<_> = pending.keys().collect();
    let mut result = Vec::with_capacity(remaining.len());
    while !remaining.is_empty() {
        let next = remaining.iter().copied().find(|id| {
            pending.get(*id).is_some_and(|manifest| {
                manifest
                    .dependencies
                    .keys()
                    .all(|dep| !remaining.contains(dep))
            })
        });
        let Some(next) = next else {
            return Err(RegistrationError::DependencyCycle(
                remaining.into_iter().cloned().collect(),
            ));
        };
        let _ = remaining.remove(next);
        result.push(next.clone());
    }
    Ok(result)
}
