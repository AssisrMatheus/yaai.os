//! Generates the typed catalogue from `messages/` into `OUT_DIR` on every build.
//! spec: docs/specs/message-catalogue.spec.md#generation

#[path = "build/generate.rs"]
mod generate;

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

/// Reads the manifest and every `messages/<bundle>/<locale>.json`, then writes `catalogue.rs`; any finding fails the
/// build.
fn main() -> Result<(), Box<dyn Error>> {
    let messages = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("messages");
    println!("cargo::rerun-if-changed=messages");
    let manifest_json = fs::read_to_string(messages.join("catalogue.json"))?;
    let manifest = generate::manifest(&manifest_json)?;
    let mut sources = Vec::new();
    for bundle in manifest.bundles.keys() {
        for locale in &manifest.locales {
            let path = messages.join(bundle).join(format!("{locale}.json"));
            match fs::read_to_string(&path) {
                Ok(text) => sources.push(generate::Source {
                    bundle: bundle.clone(),
                    locale: locale.clone(),
                    text,
                }),
                // NOTE: an absent file is reported by the generator as a missing translation; other failures stop here.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(format!("{}: {error}", path.display()).into()),
            }
        }
    }
    let code = generate::generate(&manifest_json, &sources)?;
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("cargo did not set OUT_DIR")?);
    fs::write(out.join("catalogue.rs"), code)?;
    Ok(())
}
