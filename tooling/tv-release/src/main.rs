//! Local TV release pipeline. spec: docs/tooling/tv-release.tool.md
use clap::Parser;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::{Command, ExitCode, Stdio},
};

/// Pinned release destination. Never inherit a different repository from `GH_REPO`.
const REPO: &str = "AssisrMatheus/yaai.os";
/// App signature already trusted by installed televisions.
const CERT: &str = "f32eb7f95f61a88f20bf27bccf05fc7a5e3917486253f33377ccb6b7d4a422cf";
/// Stable local output and asset basename.
const APK: &str = "work/tv-release/yaai-tv.apk";
/// Changesets owns these files alongside the consumed changeset.
const PACKAGE: &str = "apps/tv/package.json";
/// Source of release notes, including on retry.
const LOG: &str = "apps/tv/CHANGELOG.md";

/// Test, build and sign the current TV package locally by default.
#[derive(Parser)]
#[command(
    after_help = "Requires ~/.config/yaai.os/tv-signing. Outputs work/tv-release/yaai-tv.apk.\nExit: 0 success, 2 check inputs, 1 dependency failure.\nExample: bin/tv-release --publish"
)]
struct Args {
    /// Apply the TV changeset, commit, build, push main and publish the release.
    #[arg(long, conflicts_with = "resume")]
    publish: bool,
    /// Build and publish the current release commit without bumping again.
    #[arg(long)]
    resume: bool,
    /// Print one JSON result.
    #[arg(long)]
    json: bool,
}

/// Fail closed on bad input or state.
fn require(valid: bool, message: &str) -> io::Result<()> {
    if valid {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            message.to_owned(),
        ))
    }
}

/// Keep child diagnostics separate from the CLI result. No shell or interactive prompts.
fn run(command: &mut Command) -> io::Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| io::Error::other(format!("cannot run {program}: {e}")))?;
    if !output.status.success() {
        io::stderr().write_all(&output.stdout)?;
        return Err(io::Error::other(format!(
            "{program} failed ({})",
            output.status
        )));
    }
    Ok(String::from_utf8(output.stdout)
        .map_err(io::Error::other)?
        .trim()
        .to_owned())
}

/// Invoke Git from the repository root.
fn git(args: &[&str]) -> io::Result<String> {
    run(Command::new("git").args(args))
}

/// Refuse worktree edits and unrelated staged content.
fn clean() -> io::Result<()> {
    require(
        git(&["status", "--porcelain"])?.is_empty(),
        "commit or set aside changes first",
    )
}

/// Only a single TV package can be versioned here.
fn planned(plan: &Value) -> io::Result<&str> {
    let releases = plan["releases"].as_array().map_or(&[][..], Vec::as_slice);
    let [release] = releases else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected one TV changeset plan",
        ));
    };
    require(
        release["name"] == "@yaai/tv",
        "only @yaai/tv can be released",
    )?;
    release["newVersion"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing planned version"))
}

/// Read the actual package version rather than assuming the size of a bump.
fn version() -> io::Result<String> {
    let package: Value = serde_json::from_slice(&fs::read(PACKAGE)?)?;
    let value = package
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default();
    require(
        value.split('.').count() == 3
            && value
                .split('.')
                .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())),
        "expected stable TV version",
    )?;
    Ok(value.to_owned())
}

/// Pin the push destination independently of GitHub visibility.
fn upstream(origin: &str) -> bool {
    matches!(
        origin.strip_suffix(".git").unwrap_or(origin),
        "git@github.com:AssisrMatheus/yaai.os" | "https://github.com/AssisrMatheus/yaai.os"
    )
}

/// Prepare a retryable local commit before spending time on the Android build.
fn prepare(publish: bool) -> io::Result<String> {
    clean()?;
    require(
        git(&["branch", "--show-current"])? == "main",
        "release from main",
    )?;
    let origin = git(&["remote", "get-url", "--push", "origin"])?;
    require(upstream(&origin), "check the origin push URL")?;
    if publish {
        let plan = "work/tv-release/plan.json";
        let _ = run(Command::new("pnpm").args([
            "exec",
            "changeset",
            "status",
            "--allow-no-changes",
            "--output",
            plan,
        ]))?;
        let data = serde_json::from_slice(&fs::read(plan)?)?;
        let expected = planned(&data)?;
        let _ = run(Command::new("pnpm").args(["exec", "changeset", "version"]))?;
        require(
            version()? == expected,
            "Changesets version did not match the plan",
        )?;
        let _ = git(&["add", "--", ".changeset", PACKAGE, LOG])?;
        let _ = git(&[
            "commit",
            "-m",
            &format!("chore(tv): release tv-v{expected}"),
            "-m",
            "Spec-unchanged: Changesets only updates version metadata and release notes.",
        ])?;
    }
    let tag = format!("tv-v{}", version()?);
    require(
        git(&["log", "-1", "--format=%s"])? == format!("chore(tv): release {tag}"),
        "resume from the matching Changesets commit",
    )?;
    clean()?;
    git(&["rev-parse", "HEAD"])
}

/// Inspect all ABIs independently of optional native dependencies.
fn universal(entries: &str) -> bool {
    [
        "lib/armeabi-v7a/libyaai_tv.so",
        "lib/arm64-v8a/libyaai_tv.so",
    ]
    .iter()
    .all(|path| entries.lines().any(|line| line == *path))
}

/// Gradle's release variant is unsigned. Never use the household or debug variant.
fn build(config: &Path, version: &str) -> io::Result<()> {
    let sdk = config.join("sdk").canonicalize()?;
    let signer = sdk.join("build-tools/36.0.0/apksigner");
    let _ = run(Command::new(config.join("gradle"))
        .env("ANDROID_HOME", sdk)
        .args([
            "-p",
            "apps/tv",
            "--build-cache",
            "--daemon",
            "-PtvPublication=true",
            "testDebugUnitTest",
            "assembleRelease",
        ]))?;
    let unsigned = "apps/tv/build/outputs/apk/release/yaai-tv-release-unsigned.apk";
    let metadata: Value = serde_json::from_slice(&fs::read(
        "apps/tv/build/outputs/apk/release/output-metadata.json",
    )?)?;
    require(
        metadata
            .pointer("/elements/0/versionName")
            .and_then(Value::as_str)
            == Some(version)
            && metadata.get("variantName").and_then(Value::as_str) == Some("release"),
        "unexpected APK variant or version",
    )?;
    let pending = "work/tv-release/signed.apk";
    let _ = run(Command::new(&signer)
        .arg("sign")
        .arg("--ks")
        .arg(config.join("keystore"))
        .arg("--ks-pass")
        .arg(format!("file:{}", config.join("password").display()))
        .args(["--v4-signing-enabled", "false", "--out", pending, unsigned]))?;
    let cert = run(Command::new(signer).args(["verify", "--print-certs", pending]))?;
    require(
        cert.lines()
            .any(|s| s.strip_prefix("Signer #1 certificate SHA-256 digest: ") == Some(CERT)),
        "wrong signing key for installed TVs",
    )?;
    require(
        universal(&run(Command::new("unzip").args(["-Z1", pending]))?),
        "missing an ARM library",
    )?;
    require(
        fs::metadata(pending)?.len() <= 134_217_728,
        "APK exceeds the updater limit",
    )?;
    fs::rename(pending, APK)
}

/// Select one changelog entry, excluding older releases.
fn notes<'a>(log: &'a str, version: &str) -> io::Result<&'a str> {
    let body = log
        .split_once(&format!("\n## {version}\n"))
        .map_or("", |(_, s)| s);
    let entry = body.split("\n## ").next().unwrap_or_default().trim();
    require(!entry.is_empty(), "missing release notes")?;
    Ok(entry)
}

/// Non-force push and upload the exact signed bytes, then check GitHub's digest.
fn publish(commit: &str, version: &str, tag: &str) -> io::Result<String> {
    clean()?;
    require(
        git(&["rev-parse", "HEAD"])? == commit,
        "HEAD changed during the build",
    )?;
    let log = fs::read_to_string(LOG)?;
    let body = notes(&log, version)?;
    let digest = format!("sha256:{:x}", Sha256::digest(fs::read(APK)?));
    require(
        git(&["ls-remote", "--tags", "origin", &format!("refs/tags/{tag}")])?.is_empty(),
        "release tag already exists",
    )?;
    let _ = git(&["push", "origin", &format!("{commit}:refs/heads/main")])?;
    let url = run(Command::new("gh").args([
        "release", "create", tag, APK, "--repo", REPO, "--target", commit, "--title", tag,
        "--notes", body, "--latest",
    ]))?;
    let filter = r#"select(.isDraft == false and .isPrerelease == false)
        | .assets[] | select(.name == "yaai-tv.apk" and .state == "uploaded")
        | .digest"#;
    let result = run(Command::new("gh").args([
        "release",
        "view",
        tag,
        "--repo",
        REPO,
        "--json",
        "isDraft,isPrerelease,assets",
        "--jq",
        filter,
    ]))?;
    require(
        result == digest,
        "inspect the published asset and SHA-256 digest",
    )?;
    Ok(url)
}

/// Run the requested mode, serializing builds that share the output directory.
fn execute(args: &Args) -> io::Result<Value> {
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("missing home directory"))?;
    let config = home.join(".config/yaai.os/tv-signing");
    for name in ["gradle", "sdk", "keystore", "password"] {
        require(
            config.join(name).exists(),
            &format!("configure {name} per tooling/tv-release/README.md"),
        )?;
    }
    fs::create_dir_all("work/tv-release")?;
    let lock = fs::File::create("work/tv-release/lock")?;
    require(lock.try_lock().is_ok(), "another local release is running")?;
    let commit = (args.publish || args.resume)
        .then(|| prepare(args.publish))
        .transpose()?;
    let version = version()?;
    let tag = format!("tv-v{version}");
    build(&config, &version)?;
    let url = commit.map(|id| publish(&id, &version, &tag)).transpose()?;
    Ok(json!({"success":true,"tag":tag,"apk":APK,"url":url}))
}

/// Emit one result and keep recovery instructions on stderr.
fn main() -> ExitCode {
    let args = Args::parse();
    let (result, code) = match execute(&args) {
        Ok(value) => (value, 0),
        Err(error) => {
            let _ = writeln!(io::stderr(), "tv-release: {error}");
            (
                json!({"success":false,"error":error.to_string()}),
                if error.kind() == io::ErrorKind::InvalidInput {
                    2
                } else {
                    1
                },
            )
        }
    };
    if args.json {
        let _ = writeln!(io::stdout(), "{result}");
    } else if code == 0 {
        let _ = writeln!(
            io::stdout(),
            "tv-release ok {} {APK} {}",
            result
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            result
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
        );
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_destination_depends_only_on_the_upstream_url() {
        for prefix in ["git@github.com:", "https://github.com/"] {
            assert!(upstream(&format!("{prefix}{REPO}")));
            assert!(upstream(&format!("{prefix}{REPO}.git")));
            assert!(!upstream(&format!("{prefix}{REPO}-fork.git")));
        }
        assert!(!upstream("https://example.org/AssisrMatheus/yaai.os"));
    }

    #[test]
    fn only_tv_can_be_versioned() {
        let tv = json!({"name":"@yaai/tv","newVersion":"0.1.2"});
        let other = json!({"name":"other","newVersion":"0.2.0"});
        assert_eq!(planned(&json!({"releases":[tv]})).ok(), Some("0.1.2"));
        for releases in [json!([]), json!([other]), json!([tv, other])] {
            assert!(planned(&json!({"releases":releases})).is_err());
        }
    }

    #[test]
    fn release_notes_exclude_older_entries() {
        let log = "# TV\n## 1.2.3\n### Patch Changes\n- Pair TV\n\n## 1.2.2\n- Older";
        assert_eq!(
            notes(log, "1.2.3").ok(),
            Some("### Patch Changes\n- Pair TV")
        );
        assert!(notes(log, "1.2").is_err());
    }

    #[test]
    fn both_native_libraries_are_required() {
        let arm = "lib/armeabi-v7a/libyaai_tv.so";
        let arm64 = "lib/arm64-v8a/libyaai_tv.so";
        assert!(universal(&format!("{arm}\n{arm64}")));
        assert!(!universal(arm));
        assert!(!universal(arm64));
    }

    #[test]
    fn publication_requires_one_explicit_mode() {
        assert!(
            Args::try_parse_from(["tv-release"]).is_ok_and(|args| !args.publish && !args.resume)
        );
        assert!(Args::try_parse_from(["tv-release", "--publish", "--resume"]).is_err());
    }
}
