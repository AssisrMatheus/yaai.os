//! End-to-end registration checks through the manifest and discovery APIs.
//! spec: docs/specs/plugin-registry.spec.md#rules
use yaai_core::{
    Capability, Contribution, ContributionKind, InvalidId, LocalId, Manifest, PluginId,
    RegistrationError, Registry, Version, VersionReq,
};

/// Minimal bundled release for a registry fixture.
fn plugin(name: &str) -> Result<Manifest, InvalidId> {
    Ok(Manifest::new(name.parse()?, Version::new(1, 2, 0)))
}

/// Attach the same local category name to two different fixture manifests.
fn with_library(mut plugin: Manifest) -> Result<Manifest, InvalidId> {
    plugin.capabilities = [(Capability::Category, 1)].into();
    plugin.contributions = vec![Contribution {
        id: "library".parse()?,
        kind: ContributionKind::Category,
    }];
    Ok(plugin)
}

/// Dependencies precede consumers regardless of input order, with predictable ordering on ties.
#[test]
fn registration_orders_plugins_and_keeps_local_names_in_their_own_namespace() {
    let mut registry = Registry::default();
    let mut app = with_library(plugin("app").unwrap()).unwrap();
    let dep = with_library(plugin("base").unwrap()).unwrap();
    app.dependencies = [(dep.id.clone(), "^1.1".parse().unwrap())].into();
    registry
        .register([app, plugin("alpha").unwrap(), dep])
        .unwrap();
    let order: Vec<_> = registry
        .active()
        .map(|plugin| plugin.id.to_string())
        .collect();
    assert_eq!(order, ["alpha", "base", "app"]);
    let libraries: Vec<_> = registry
        .contributions(Capability::Category)
        .map(|(plugin, _)| plugin.to_string())
        .collect();
    assert_eq!(libraries, ["base", "app"]);
}

/// Rejected batches never leak earlier entries into the visible registry.
#[test]
fn a_bad_dependency_or_cycle_rejects_the_entire_batch() {
    let mut registry = Registry::default();
    let base = plugin("base").unwrap();
    registry.register([base.clone()]).unwrap();
    let before = registry.clone();
    let mut app = plugin("app").unwrap();
    app.dependencies = [(base.id.clone(), "^2".parse().unwrap())].into();
    assert_eq!(
        registry.register([plugin("alpha").unwrap(), app.clone()]),
        Err(RegistrationError::IncompatibleDependency(base.id.clone()))
    );
    assert_eq!(registry, before);
    let mut second = plugin("second").unwrap();
    app.dependencies = [(second.id.clone(), VersionReq::STAR)].into();
    assert_eq!(
        registry.register([app.clone()]),
        Err(RegistrationError::MissingDependency(second.id.clone()))
    );
    second.dependencies = [(app.id.clone(), VersionReq::STAR)].into();
    assert_eq!(
        registry.register([second.clone(), app.clone()]),
        Err(RegistrationError::DependencyCycle(vec![app.id, second.id]))
    );
    assert_eq!(
        registry.register([plugin("alpha").unwrap(), base.clone()]),
        Err(RegistrationError::DuplicatePlugin(base.id))
    );
    assert_eq!(registry, before);
}

/// Incorrect protocols and category references are rejected before publication.
#[test]
fn only_valid_declared_families_and_local_references_are_published() {
    let mut registry = Registry::default();
    let mut app = with_library(plugin("app").unwrap()).unwrap();
    let id: LocalId = "library".parse().unwrap();
    app.contributions.push(Contribution {
        id: id.clone(),
        kind: ContributionKind::Category,
    });
    assert_eq!(
        registry.register([app.clone()]),
        Err(RegistrationError::DuplicateContribution(id.clone()))
    );
    app.contributions = vec![Contribution {
        id: "screen".parse().unwrap(),
        kind: ContributionKind::Screen {
            category: id.clone(),
        },
    }];
    assert_eq!(
        registry.register([app.clone()]),
        Err(RegistrationError::UndeclaredCapability(Capability::Screen))
    );
    app.capabilities = [(Capability::Screen, 2)].into();
    assert_eq!(
        registry.register([app.clone()]),
        Err(RegistrationError::UnsupportedCapability(
            Capability::Screen,
            2
        ))
    );
    app.capabilities = [(Capability::Screen, 1)].into();
    assert_eq!(
        registry.register([app.clone()]),
        Err(RegistrationError::MissingCategory(id))
    );
    app.format = 0;
    assert_eq!(
        registry.register([app]),
        Err(RegistrationError::UnsupportedManifest(0))
    );
    assert_eq!(registry, Registry::default());
    for invalid in ["", "-plugin", "a-", "a.b", "a--b", "1a", "A"] {
        assert_eq!(invalid.parse::<PluginId>(), Err(InvalidId));
    }
}

/// A live dependency can disappear only after all enabled dependents are disabled.
#[test]
fn disabling_and_reenabling_preserves_both_dependencies_and_visible_contributions() {
    let mut registry = Registry::default();
    let base = with_library(plugin("base").unwrap()).unwrap();
    let mut app = with_library(plugin("app").unwrap()).unwrap();
    app.dependencies = [(base.id.clone(), "^1".parse().unwrap())].into();
    registry.register([app.clone(), base.clone()]).unwrap();
    let before = registry.clone();
    assert_eq!(
        registry.set_enabled(&base.id, false),
        Err(RegistrationError::ActiveDependent(app.id.clone()))
    );
    assert_eq!(registry, before);
    registry.set_enabled(&app.id, false).unwrap();
    registry.set_enabled(&app.id, false).unwrap();
    assert_eq!(registry.contributions(Capability::Category).count(), 1);
    registry.set_enabled(&base.id, false).unwrap();
    assert_eq!(registry.contributions(Capability::Category).count(), 0);
    assert_eq!(
        registry.set_enabled(&app.id, true),
        Err(RegistrationError::DisabledDependency(base.id.clone()))
    );
    let mut newcomer = plugin("newcomer").unwrap();
    newcomer.dependencies = [(base.id.clone(), VersionReq::STAR)].into();
    assert_eq!(
        registry.register([newcomer]),
        Err(RegistrationError::DisabledDependency(base.id.clone()))
    );
    registry.set_enabled(&base.id, true).unwrap();
    registry.set_enabled(&app.id, true).unwrap();
    registry.set_enabled(&app.id, true).unwrap();
    assert_eq!(registry, before);
}

/// Themes use the normal release gate and selection falls back only to another enabled theme.
#[test]
fn disabling_a_theme_changes_which_bundled_program_can_run() {
    let mut registry = Registry::default();
    let vision = Manifest::theme("vision".parse().unwrap(), Version::new(1, 2, 0));
    let fixture = Manifest::theme("fixture".parse().unwrap(), Version::new(2, 1, 0));
    let sample = plugin("sample").unwrap();
    let mut dependent = plugin("dependent").unwrap();
    dependent.dependencies = [(vision.id.clone(), VersionReq::STAR)].into();
    assert_eq!(
        registry.register([dependent, vision.clone()]),
        Err(RegistrationError::ThemeDependency(vision.id.clone()))
    );
    assert_eq!(
        registry.register([with_library(vision.clone()).unwrap()]),
        Err(RegistrationError::ThemeContributions(vision.id.clone()))
    );
    registry
        .register([fixture.clone(), sample.clone(), vision.clone()])
        .unwrap();
    assert_eq!(
        registry.select_theme(&sample.id),
        Err(RegistrationError::UnknownTheme(sample.id))
    );
    assert_eq!(registry.select_theme(&fixture.id), Ok(&fixture));
    registry.set_enabled(&fixture.id, false).unwrap();
    assert_eq!(registry.select_theme(&fixture.id), Ok(&vision));
    registry.set_enabled(&vision.id, false).unwrap();
    assert_eq!(
        registry.select_theme(&vision.id),
        Err(RegistrationError::NoEnabledTheme)
    );
    registry.set_enabled(&fixture.id, true).unwrap();
    assert_eq!(registry.select_theme(&vision.id), Ok(&fixture));
}
