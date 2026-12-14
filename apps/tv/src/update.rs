//! Signed TV release selection and private GitHub transport.
//! spec: docs/repo/ci.md#tv-releases
use serde::Deserialize;
use std::io::{Read, Write};

/// Maximum universal APK size, including both ARM targets.
const MAX_BYTES: u64 = 128 * 1024 * 1024;

/// Stable release metadata from GitHub.
#[derive(Deserialize)]
struct Release {
    /// Version with the TV namespace.
    tag_name: String,
    /// Never offer unpublished builds.
    draft: bool,
    /// Exclude preview channels.
    prerelease: bool,
    /// Uploaded files only.
    assets: Vec<Asset>,
}

/// The numeric ID keeps the token bound to a fixed API origin.
#[derive(Deserialize)]
struct Asset {
    /// GitHub asset identifier.
    id: u64,
    /// Published file name.
    name: String,
    /// Expected bytes.
    size: u64,
    /// GitHub's prefixed content digest.
    digest: Option<String>,
}

/// Match the Gradle version code without accepting overflow or preview tags.
fn version(tag: &str) -> Option<i32> {
    let mut parts = tag.strip_prefix("tv-v")?.split('.');
    let mut component = |max| {
        let text = parts.next()?;
        let number = text.parse::<i32>().ok()?;
        (number.to_string() == text && (0..=max).contains(&number)).then_some(number)
    };
    let code = component(2099)?
        .checked_mul(1_000_000)?
        .checked_add(component(999)?.checked_mul(1000)?)?
        .checked_add(component(999)?)?;
    parts.next().is_none().then_some(code)
}

/// Hide the action unless an upgrade can be verified.
fn candidate(release: Release, installed: i32) -> Option<(i32, Asset)> {
    let code = version(&release.tag_name)?;
    if release.draft || release.prerelease || code <= installed {
        return None;
    }
    let apk = release
        .assets
        .into_iter()
        .find(|a| a.name == "yaai-tv.apk")?;
    let hash = apk.digest.as_deref()?.strip_prefix("sha256:")?;
    (hash.len() == 64
        && hash.bytes().all(|b| b.is_ascii_hexdigit())
        && (1..=MAX_BYTES).contains(&apk.size))
    .then_some((code, apk))
}

/// Verify while streaming. A truncated or oversized response never reaches the installer.
fn copy_apk(mut body: impl Read, mut file: impl Write, apk: &Asset) -> Option<()> {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    let mut total = 0_u64;
    let mut chunk = [0; 8192];
    loop {
        let count = body.read(&mut chunk).ok()?;
        if count == 0 {
            break;
        }
        total = total.checked_add(u64::try_from(count).ok()?)?;
        if total > apk.size {
            return None;
        }
        let bytes = chunk.get(..count)?;
        digest.update(bytes);
        file.write_all(bytes).ok()?;
    }
    let actual = format!("sha256:{:x}", digest.finalize());
    (total == apk.size && apk.digest.as_ref() == Some(&actual)).then_some(())
}

#[cfg(target_os = "android")]
mod android {
    use super::{candidate, copy_apk};
    use jni::{
        EnvUnowned,
        errors::ThrowRuntimeExAndDefault,
        objects::{JObject, JString},
    };
    use reqwest::{blocking::Client, header::LOCATION, redirect::Policy};
    use std::{io::Read, time::Duration};

    /// Only this endpoint receives the installation credential.
    const API: &str = "https://api.github.com/repos/AssisrMatheus/yaai.os/releases";

    /// Recheck the latest build on activation. Never pass a bearer token to the CDN.
    fn check(token: &str, installed: i32, path: &str) -> Option<i32> {
        let client = Client::builder()
            .https_only(true)
            .use_native_tls()
            .redirect(Policy::none())
            .user_agent("yaai-tv")
            .timeout(Duration::from_secs(180))
            .build()
            .ok()?;
        let api = |suffix: &str| client.get(format!("{API}/{suffix}")).bearer_auth(token);
        let mut bytes = Vec::new();
        let response = api("latest").timeout(Duration::from_secs(15)).send().ok()?;
        if matches!(response.status().as_u16(), 401 | 403 | 404) {
            return Some(-1);
        }
        let _ = response
            .error_for_status()
            .ok()?
            .take(512 * 1024)
            .read_to_end(&mut bytes)
            .ok()?;
        let (code, apk) = candidate(serde_json::from_slice(&bytes).ok()?, installed)?;
        if !path.is_empty() {
            let mut body = api(&format!("assets/{}", apk.id))
                .header("Accept", "application/octet-stream")
                .send()
                .ok()?;
            if body.status().is_redirection() {
                let url = reqwest::Url::parse(body.headers().get(LOCATION)?.to_str().ok()?).ok()?;
                if url.host_str() != Some("release-assets.githubusercontent.com") {
                    return None;
                }
                body = client.get(url).send().ok()?;
            }
            copy_apk(
                body.error_for_status().ok()?,
                std::fs::File::create(path).ok()?,
                &apk,
            )?;
        }
        Some(code)
    }

    /// A metadata probe passes zero as the installed code to distinguish current from failure.
    /// Return -1 for denied access, zero for failure or the verified release code.
    #[expect(unsafe_code, reason = "JVM entry point")]
    #[unsafe(no_mangle)]
    extern "system" fn Java_os_yaai_tv_TvUpdate_release<'local>(
        mut unowned: EnvUnowned<'local>,
        _host: JObject<'local>,
        token: JString<'local>,
        installed: i32,
        path: JString<'local>,
    ) -> i32 {
        unowned
            .with_env(|_| -> jni::errors::Result<i32> {
                Ok(check(&token.to_string(), installed, &path.to_string()).unwrap_or_default())
            })
            .resolve::<ThrowRuntimeExAndDefault>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_verified_newer_stable_tv_builds() {
        let release = || Release {
            tag_name: "tv-v0.1.1".into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                id: 10,
                name: "yaai-tv.apk".into(),
                size: 3,
                digest: Some(
                    "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                        .into(),
                ),
            }],
        };
        assert_eq!(version("tv-v1.23.456"), Some(1_023_456));
        for tag in ["tv-v1.1000.1", "tv-v1.1.2-beta", "v1.1.2", "tv-v1.1.1.1"] {
            assert_eq!(version(tag), None);
        }
        assert!(candidate(release(), 1001).is_none());
        assert!(
            candidate(
                Release {
                    prerelease: true,
                    ..release()
                },
                1
            )
            .is_none()
        );
        let Some((1001, apk)) = candidate(release(), 1000) else {
            panic!("missing upgrade")
        };
        assert_eq!(apk.id, 10);
        assert!(copy_apk(&b"abc"[..], Vec::new(), &apk).is_some());
        for invalid in ["ab", "abd", "abcd"] {
            assert!(copy_apk(invalid.as_bytes(), Vec::new(), &apk).is_none());
        }
    }
}
