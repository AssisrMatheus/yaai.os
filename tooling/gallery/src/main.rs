//! Check the on-disk component documents against the actual gallery inventory.
//! spec: docs/tooling/gallery.tool.md#commands
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

/// Discovers component documents, excluding the authoring template.
fn check(directory: &Path, out: &mut impl Write, err: &mut impl Write) -> io::Result<ExitCode> {
    let mut docs = BTreeSet::new();
    for file in fs::read_dir(directory)? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".component.md") && name != "_template.component.md" {
            let _inserted = docs.insert(name.into_owned());
        }
    }
    inventory(&docs.iter().map(String::as_str).collect(), out, err)
}

/// Reports documentation and gallery entries that have lost their counterpart.
fn inventory(
    docs: &BTreeSet<&str>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<ExitCode> {
    let examples = gallery::cases()
        .map(gallery::Case::document)
        .collect::<BTreeSet<_>>();
    for missing in docs.difference(&examples) {
        writeln!(err, "E_GALLERY add an example for {missing}")?;
    }
    for missing in examples.difference(docs) {
        writeln!(err, "E_DOCUMENT add the component document {missing}")?;
    }
    if &examples == docs {
        writeln!(
            out,
            "gallery ok components={} cases={}",
            docs.len(),
            gallery::cases().count()
        )?;
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(2))
    }
}

/// Runs the registry check from any working directory.
fn run() -> io::Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    match (
        args.next().as_deref().and_then(std::ffi::OsStr::to_str),
        args.next(),
    ) {
        (Some("check"), None) => check(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/components")
                .as_path(),
            &mut out,
            &mut err,
        ),
        (Some("--help" | "-h"), None) => {
            writeln!(out, "bin/gallery check | open hearth | open orbit")?;
            Ok(ExitCode::SUCCESS)
        }
        _ => {
            writeln!(
                err,
                "E_USAGE run bin/gallery check or bin/gallery open hearth|orbit"
            )?;
            Ok(ExitCode::from(2))
        }
    }
}

/// Maps a filesystem or output failure to the tooling exit contract.
fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        let _written = writeln!(io::stderr().lock(), "E_IO {error}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    //! The inventory must catch drift in either direction.
    use super::*;

    /// spec: docs/tooling/gallery.tool.md#commands
    #[test]
    fn new_document_and_deleted_document_report_separate_repairs() {
        let docs = BTreeSet::from(["hearth-choice.component.md", "new.component.md"]);
        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(
            inventory(&docs, &mut out, &mut err).ok(),
            Some(ExitCode::from(2))
        );
        assert_eq!(out, b"");
        assert_eq!(err, b"E_GALLERY add an example for new.component.md\nE_DOCUMENT add the component document orbit-station.component.md\n");
    }
}
