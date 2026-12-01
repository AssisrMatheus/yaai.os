//! Headless replay of messages at the native adapter boundary.
//! spec: docs/specs/gpui-adapter.spec.md

use super::*;
use crate::{
    host::{Command, Event, Route},
    launch::Theme,
};
use yaai_sample_library::{Key, Region, Task};

/// Start with enough logical items to force a viewport change.
fn host(launch: Launch) -> Host {
    Host::new(
        launch,
        Model::new(12, NonZeroUsize::MIN, Language::English),
        true,
    )
}

/// A hidden screen receives and reconciles its own outstanding result.
#[test]
fn hidden_completion_preserves_selection_and_focus() {
    let mut host = host(Launch::default());
    let _ = host.update(Event::Remote(Key::Down));
    let Some(Command::Screen(Effect::Save { request, item })) = host.update(Event::Remote(Key::Ok))
    else {
        panic!("a focused title must issue a save");
    };
    assert_eq!(item, 1);
    let _ = host.update(Event::Remote(Key::Back));
    assert!(!host.route.collection());
    let _ = host.update(Event::Screen(Msg::Finished {
        request,
        outcome: SaveResult::Saved,
    }));
    let _ = host.update(Event::Remote(Key::Ok));
    let view = host.screen.view();
    assert!(host.route.collection());
    assert_eq!(
        (view.focused, view.selected, view.task),
        (Some(1), Some(1), Task::Saved)
    );
}

/// Gallery navigation, mode switching and Back return to the original rail.
#[test]
fn gallery_returns_to_orbit_and_retains_screen_language() {
    let mut host = host(Launch {
        theme: Theme::Orbit,
        gallery: true,
        ..Launch::default()
    });
    let _ = host.update(Event::Remote(Key::Right));
    assert_eq!(host.case, 1);
    let _ = host.update(Event::Remote(Key::Ok));
    assert!(host.alternate);
    let _ = host.update(Event::Remote(Key::Back));
    assert!(!host.gallery);
    assert!(matches!(
        host.route,
        Route::Orbit(orbit_components::Route::Rail)
    ));
    let _ = host.update(Event::Remote(Key::Ok));
    assert!(host.route.collection());
    let _ = host.update(Event::Action(Region::Language));
    assert_eq!(host.screen.view().locale, Language::FrenchCanada);
    let _ = host.update(Event::Remote(Key::Back));
    let _ = host.update(Event::Remote(Key::Right));
    let _ = host.update(Event::Remote(Key::Right));
    let _ = host.update(Event::Remote(Key::Ok));
    assert!(!host.alternate);
    assert_eq!(host.screen.view().locale, Language::FrenchCanada);
}

/// The small window and TV output classes bound the number of rendered titles.
#[test]
fn viewing_distance_scales_with_logical_viewport() {
    for (w, h, rem, rows) in [
        (800., 480., 16, 7),
        (1280., 720., 16, 12),
        (1920., 1080., 24, 12),
        (3840., 2160., 48, 12),
    ] {
        let (scale, capacity) = viewport(size(px(w), px(h)));
        assert_eq!((scale, capacity.get()), (rem, rows));
    }
}

/// An overlapping title reuses its translation in the same locale.
#[test]
fn viewport_reuses_translations_and_locale_change_refreshes_them() {
    let mut model = Model::new(3, NonZeroUsize::MIN, Language::English);
    let mut formats = Formatters::new();
    let en = Strings::new(Locale::En, &mut formats).expect("English catalogue");
    let fr = Strings::new(Locale::FrCa, &mut formats).expect("Canadian French catalogue");
    let mut before = materialise(model.view(), &mut formats, &en, &[]);
    let cached = gpui::SharedString::from("retained overscan title");
    before.get_mut(1).expect("overscan row").title = cached.clone();
    let _ = model.update(Msg::Remote(Key::Down));
    let after = materialise(model.view(), &mut formats, &en, &before);
    assert_eq!(after.get(1).expect("revealed row").title, cached);
    let _ = model.update(Msg::LanguageChanged(Language::FrenchCanada));
    let french = materialise(model.view(), &mut formats, &fr, &[]);
    assert_eq!(
        french.get(1).expect("translated row").title.as_ref(),
        "Titre 2"
    );
}

/// The three settings resolve complete locale-owned sentences before a view reads them.
#[test]
fn setting_labels_include_translated_values_in_every_shipped_locale() {
    for (locale, theme, mode, language) in [
        (
            Locale::En,
            "Theme: Orbit",
            "Mode: Dawn",
            "Interface language: English",
        ),
        (
            Locale::FrCa,
            "Thème : Orbit",
            "Mode : Aube",
            "Langue de l’interface : Français (Canada)",
        ),
        (
            Locale::PtBr,
            "Tema: Orbit",
            "Modo: Amanhecer",
            "Idioma da interface: Português (Brasil)",
        ),
    ] {
        let labels = Strings::new(locale, &mut Formatters::new()).expect("valid shipped catalogue");
        assert_eq!(labels.theme(Theme::Orbit).name.as_ref(), theme);
        assert_eq!(labels.theme(Theme::Orbit).mode(true).as_ref(), mode);
        assert_eq!(labels.language_setting.as_ref(), language);
    }
}

/// Resolving either theme preserves the calibrated text scale and focus outline at all viewport rems.
#[test]
fn theme_metrics_preserve_measured_interface_dimensions() {
    for theme in [Theme::Hearth, Theme::Orbit] {
        for alternate in [false, true] {
            let style = Appearance::new(theme, alternate).metrics;
            assert_eq!(style.body.size, gpui::rems(1.25));
            assert_eq!(style.body.weight, gpui::FontWeight::NORMAL);
            assert_eq!(style.heading.size, gpui::rems(1.875));
            assert_eq!(style.heading.weight, gpui::FontWeight::BOLD);
            assert_eq!(style.rest, px(1.));
            assert_eq!(style.control, px(2.));
        }
    }
}
