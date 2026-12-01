//! The build-time generator: what it accepts and every catalogue it refuses.
//! spec: docs/specs/message-catalogue.spec.md#generation
#[path = "../build/generate.rs"]
mod generate;

use std::path::Path;

use generate::{GenerateError, Source, generate, manifest};

/// Two locales and one plugin bundle; `en` is the default.
const MANIFEST: &str = r#"{"locales": ["en", "fr-CA"], "bundles": {"sample": "plugin"}}"#;

/// A source of the `sample` bundle.
fn source(locale: &str, text: &str) -> Source {
    Source {
        bundle: "sample".to_owned(),
        locale: locale.to_owned(),
        text: text.to_owned(),
    }
}

/// Generates from an `en` and an `fr-CA` source of the `sample` bundle.
fn run(en: &str, fr: &str) -> Result<String, GenerateError> {
    generate(MANIFEST, &[source("en", en), source("fr-CA", fr)])
}

/// One message under the key `label`.
fn one(text: &str) -> String {
    format!(r#"{{"label": {text:?}}}"#)
}

#[test]
fn the_shipped_messages_generate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("messages");
    let manifest_json = std::fs::read_to_string(root.join("catalogue.json"))
        .expect("messages/catalogue.json is readable");
    let declared = manifest(&manifest_json).expect("messages/catalogue.json is valid");
    let mut sources = Vec::new();
    for bundle in declared.bundles.keys() {
        for locale in &declared.locales {
            let path = root.join(bundle).join(format!("{locale}.json"));
            let text =
                std::fs::read_to_string(&path).expect("every bundle has every declared locale");
            sources.push(Source {
                bundle: bundle.clone(),
                locale: locale.clone(),
                text,
            });
        }
    }
    assert!(!sources.is_empty(), "guard: no message files were read");
    assert!(generate(&manifest_json, &sources).is_ok());
}

#[test]
fn generation_is_deterministic() {
    let en = one("{count, plural, one {# task} other {# tasks}}");
    let fr = one("{count, plural, one {# tâche} other {# tâches}}");
    assert_eq!(run(&en, &fr), run(&en, &fr));
}

#[test]
fn a_key_missing_from_a_declared_locale_fails_the_build() {
    let result = run(
        r#"{"label": "Library", "title": "Title"}"#,
        r#"{"label": "Bibliothèque"}"#,
    );
    assert_eq!(
        result,
        Err(GenerateError::MissingKey {
            locale: "fr-CA".to_owned(),
            key: "sample.title".to_owned()
        })
    );
}

#[test]
fn a_key_the_default_locale_lacks_fails_the_build() {
    let result = run(
        &one("Library"),
        r#"{"label": "Bibliothèque", "extra": "En trop"}"#,
    );
    assert_eq!(
        result,
        Err(GenerateError::ExtraKey {
            locale: "fr-CA".to_owned(),
            key: "sample.extra".to_owned()
        })
    );
}

#[test]
fn a_bundle_without_a_declared_locale_fails_the_build() {
    let result = generate(MANIFEST, &[source("en", &one("Library"))]);
    assert_eq!(
        result,
        Err(GenerateError::MissingSource {
            bundle: "sample".to_owned(),
            locale: "fr-CA".to_owned()
        })
    );
}

#[test]
fn an_undeclared_bundle_or_locale_fails_the_build() {
    let stray = Source {
        bundle: "unknown".to_owned(),
        locale: "en".to_owned(),
        text: one("x"),
    };
    let result = generate(
        MANIFEST,
        &[source("en", &one("a")), source("fr-CA", &one("b")), stray],
    );
    assert!(matches!(result, Err(GenerateError::Undeclared { bundle, .. }) if bundle == "unknown"));
    let german = source("de", &one("c"));
    let result = generate(
        MANIFEST,
        &[source("en", &one("a")), source("fr-CA", &one("b")), german],
    );
    assert!(matches!(result, Err(GenerateError::Undeclared { locale, .. }) if locale == "de"));
}

#[test]
fn malformed_icu_fails_the_build() {
    assert!(matches!(
        run(&one("{count, plural, one {# task}"), &one("x")),
        Err(GenerateError::Parse { .. })
    ));
}

#[test]
fn plural_and_select_require_an_other_case() {
    for text in ["{n, plural, one {#}}", "{s, select, a {A}}"] {
        let message = one(text);
        assert!(
            matches!(run(&message, &message), Err(GenerateError::Parse { .. })),
            "generate: {text:?} has no other case but is accepted"
        );
    }
}

#[test]
fn locales_must_agree_on_arguments() {
    let result = run(
        &one("{count, number} items"),
        &one("{total, number} éléments"),
    );
    assert!(matches!(result, Err(GenerateError::Arguments { locale, .. }) if locale == "fr-CA"));
}

#[test]
fn one_argument_cannot_take_two_kinds() {
    let message = one("{count} and {count, number}");
    assert!(matches!(
        run(&message, &message),
        Err(GenerateError::Arguments { .. })
    ));
}

#[test]
fn unsupported_constructs_are_refused_with_the_alternative() {
    for text in [
        "{when, time}",
        "<b>bold</b>",
        "{n, number, percent}",
        "{d, date, full}",
        "{d, date, ::yyyyMMdd}",
    ] {
        let message = one(text);
        assert!(
            matches!(
                run(&message, &message),
                Err(GenerateError::Unsupported { .. })
            ),
            "generate: {text:?} is accepted but the renderer cannot render it"
        );
    }
}

#[test]
fn names_must_become_rust_identifiers() {
    let bad_key = r#"{"Label": "x"}"#;
    assert!(matches!(run(bad_key, bad_key), Err(GenerateError::Name(_))));
    let keyword = one("{type}");
    assert!(matches!(
        run(&keyword, &keyword),
        Err(GenerateError::Name(_))
    ));
}

#[test]
fn the_manifest_declares_tags_and_bundle_owners() {
    let declared = manifest(MANIFEST).expect("the fixture manifest is valid");
    assert_eq!(declared.locales, ["en", "fr-CA"]);
    assert_eq!(declared.bundles.get("sample"), Some(&"Plugin"));
    for bad in [
        r#"{"locales": [], "bundles": {"core": "host"}}"#,
        r#"{"locales": ["en", "en"], "bundles": {"core": "host"}}"#,
        r#"{"locales": ["fr-ca"], "bundles": {"core": "host"}}"#,
        r#"{"locales": ["en"], "bundles": {"core": "vendor"}}"#,
        r#"{"locales": ["en"], "bundles": {}}"#,
        "[]",
    ] {
        assert!(
            matches!(manifest(bad), Err(GenerateError::Manifest(_))),
            "manifest: {bad} is accepted"
        );
    }
}
