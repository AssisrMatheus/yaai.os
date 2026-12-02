//! Stage libmpv's dependency closure and relocate it beside the application.
//! spec: docs/tooling/playback-runtime.tool.md#commands

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

/// Capture a builder tool's output, failing before publishing partial runtime data.
fn output(command: &mut Command) -> io::Result<String> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(io::Error::other(format!("E_LIBRARY: {command:?} failed")));
    }
    String::from_utf8(result.stdout).map_err(io::Error::other)
}

/// Identify dynamically linked dependencies without executing the library.
fn dependencies(path: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    if cfg!(target_os = "macos") {
        let listing = output(Command::new("otool").arg("-L").arg(path))?;
        listing
            .lines()
            .skip(2)
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| !name.starts_with("/usr/lib/") && !name.starts_with("/System/"))
            .map(|name| {
                let resolved = if let Some(local) = name
                    .strip_prefix("@rpath/")
                    .or_else(|| name.strip_prefix("@loader_path/"))
                {
                    path.parent()
                        .ok_or_else(|| io::Error::other("E_LIBRARY: missing loader directory"))?
                        .join(local)
                } else {
                    PathBuf::from(name)
                };
                if !resolved.is_absolute() || !resolved.is_file() {
                    return Err(io::Error::other(format!(
                        "E_LIBRARY: cannot resolve dependency {name} of {}",
                        path.display()
                    )));
                }
                Ok((name.to_owned(), resolved))
            })
            .collect()
    } else {
        let listing = output(Command::new("ldd").arg(path))?;
        if listing.contains("not found") {
            return Err(io::Error::other(
                "E_LIBRARY: install missing libmpv dependencies on the builder",
            ));
        }
        Ok(listing
            .lines()
            .filter_map(|line| line.split("=>").nth(1))
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| name.starts_with('/'))
            .filter(|name| {
                !matches!(
                    Path::new(name).file_name().and_then(|name| name.to_str()),
                    Some(
                        "libc.so.6" | "libm.so.6" | "libpthread.so.0" | "libdl.so.2" | "librt.so.1"
                    )
                )
            })
            .map(|name| (name.to_owned(), PathBuf::from(name)))
            .collect())
    }
}

/// Copy the exact supported builder library and every non-system dependency.
pub(super) fn prepare(staging: &Path) -> io::Result<()> {
    let version = output(Command::new("mpv").arg("--version"))?;
    if !version
        .lines()
        .next()
        .is_some_and(|line| line.starts_with("mpv v0.42.0 ") || line == "mpv v0.42.0")
    {
        return Err(io::Error::other(
            "E_LIBRARY: builder must provide mpv/libmpv 0.42.0",
        ));
    }
    let root = if cfg!(target_os = "macos") {
        let prefix = output(Command::new("brew").args(["--prefix", "mpv"]))?;
        Path::new(prefix.trim()).join("lib/libmpv.2.dylib")
    } else {
        let prefix = output(Command::new("pkg-config").args(["--variable=libdir", "mpv"]))?;
        Path::new(prefix.trim()).join("libmpv.so.2")
    };
    let destination = staging.join("lib");
    fs::create_dir_all(&destination)?;
    let mut pending = vec![root];
    let mut originals = BTreeMap::new();
    while let Some(source) = pending.pop() {
        let name = source
            .file_name()
            .ok_or_else(|| io::Error::other("E_LIBRARY: missing library filename"))?;
        let target = destination.join(name);
        if let Some(original) = originals.get(name) {
            if fs::read(&source)? != fs::read(original)? {
                return Err(io::Error::other("E_LIBRARY: dependency filename collision"));
            }
            continue;
        }
        let _ = originals.insert(name.to_os_string(), source.clone());
        let links = dependencies(&source)?;
        let _ = fs::copy(&source, &target)?;
        // Builder libraries may be read-only; relocation changes only the staged copy.
        super::run(Command::new("chmod").arg("u+w").arg(&target))?;
        if cfg!(target_os = "macos") {
            for (original, link) in &links {
                let name = link
                    .file_name()
                    .ok_or_else(|| io::Error::other("E_LIBRARY: missing dependency filename"))?;
                super::run(
                    Command::new("install_name_tool")
                        .arg("-change")
                        .arg(original)
                        .arg(format!("@loader_path/{}", name.to_string_lossy()))
                        .arg(&target),
                )?;
            }
            super::run(
                Command::new("install_name_tool")
                    .arg("-id")
                    .arg(format!("@loader_path/{}", name.to_string_lossy()))
                    .arg(&target),
            )?;
            super::run(
                Command::new("codesign")
                    .args(["--force", "--sign", "-"])
                    .arg(&target),
            )?;
        } else {
            super::run(
                Command::new("patchelf")
                    .args(["--set-rpath", "$ORIGIN"])
                    .arg(&target),
            )?;
        }
        pending.extend(links.into_iter().map(|(_, path)| path));
    }
    Ok(())
}
