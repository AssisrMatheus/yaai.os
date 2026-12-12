//! Render the checked TV catalogue for Android's resource compiler.
//! spec: docs/architecture/platforms.md#tv-home-surface
mod support;

use std::io::Write as _;
use std::{fmt::Write, fs, io, path::Path, process::ExitCode};
use yaai_i18n::{Formatters, Locale};

/// Quote an Android string, preserving deliberate spacing and line breaks.
fn quoted(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

/// Emit the same language order that native negotiation uses.
fn generate(root: &Path) -> io::Result<()> {
    let mut formats = Formatters::new();
    let mut config = String::from(
        "<locale-config xmlns:android=\"http://schemas.android.com/apk/res/android\">\n",
    );
    for locale in Locale::ALL {
        let tag = locale.tag();
        writeln!(config, "  <locale android:name=\"{tag}\"/>").map_err(io::Error::other)?;
        let folder = if locale == Locale::DEFAULT {
            root.join("values")
        } else {
            root.join(format!("values-b+{}", tag.replace('-', "+")))
        };
        fs::create_dir_all(&folder)?;
        let mut xml = String::from("<resources>\n");
        if locale == Locale::DEFAULT {
            xml.push_str("<string-array name=\"supported_languages\" translatable=\"false\">\n");
            for declared in Locale::ALL {
                writeln!(xml, "<item>{}</item>", declared.tag()).map_err(io::Error::other)?;
            }
            xml.push_str("</string-array>\n");
        }
        for message in support::TV {
            let key = message.key().trim_start_matches("tv.").replace('-', "_");
            let text = message
                .render(locale, &mut formats)
                .map_err(io::Error::other)?;
            writeln!(xml, "<string name=\"{key}\">\"{}\"</string>", quoted(&text))
                .map_err(io::Error::other)?;
        }
        xml.push_str("</resources>\n");
        fs::write(folder.join("tv.xml"), xml)?;
    }
    config.push_str("</locale-config>\n");
    fs::create_dir_all(root.join("xml"))?;
    fs::write(root.join("xml/locales.xml"), config)
}

/// Gradle supplies the generated resource root.
fn main() -> ExitCode {
    let Some(root) = std::env::args_os().nth(1) else {
        return ExitCode::from(2);
    };
    match generate(Path::new(&root)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "TV resources: {error}");
            ExitCode::FAILURE
        }
    }
}
