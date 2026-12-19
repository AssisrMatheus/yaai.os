//! One short-lived, same-subnet HTTP handoff. The QR fragment never reaches HTTP.
//! screen: docs/screens/service-pairing.screen.md#data
//! spec: docs/specs/youtube-source.spec.md#device-authorization
use crate::remote::{Connection, nearby};
use openssl::symm::{Cipher, decrypt_aead};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    time::{Duration, Instant},
};

/// Maximum hex-encoded ciphertext length for a GitHub PAT submission.
const MAX_GITHUB_HEX: usize = 1080;
/// Maximum hex-encoded ciphertext length for a `YouTube` OAuth client JSON submission.
const MAX_OAUTH_HEX: usize = 4096;
/// Maximum byte length for a user-supplied OAuth client identifier or secret.
const MAX_OAUTH_FIELD: usize = 512;
/// Required host suffix for Google OAuth client identifiers.
const GOOGLE_CLIENT_SUFFIX: &str = ".apps.googleusercontent.com";

/// Which credential payload the temporary phone handoff accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PayloadKind {
    /// Fine-grained GitHub personal access token for private TV updates.
    GitHubToken,
    /// User-supplied Google Cloud OAuth client ID and secret JSON object.
    YouTubeOAuth,
}

impl PayloadKind {
    /// Maximum accepted hex ciphertext length for this payload kind.
    const fn max_hex(self) -> usize {
        match self {
            Self::GitHubToken => MAX_GITHUB_HEX,
            Self::YouTubeOAuth => MAX_OAUTH_HEX,
        }
    }

    /// Maximum accepted `Content-Length` (`"box="` prefix plus hex payload).
    const fn max_body(self) -> usize {
        self.max_hex().saturating_add(4)
    }
}

/// The TV shows the URL only after binding succeeds.
struct Page<'a> {
    /// Bound LAN `ip:port` authority.
    authority: String,
    /// Translated phone HTML page.
    html: &'a str,
    /// Bundled browser script (`phone.js`).
    script: &'a str,
    /// Ephemeral AES-256 key sent only in the QR fragment.
    key: &'a [u8],
    /// Expected payload schema after AES-GCM decryption.
    kind: PayloadKind,
}

/// Validate a decrypted GitHub personal access token.
fn validate_github_token(token: String) -> Option<String> {
    let suffix = token.strip_prefix("github_pat_")?;
    ((20..=501).contains(&suffix.len())
        && suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    .then_some(token)
}

/// Validate a decrypted user-supplied Google Cloud OAuth client JSON object.
fn validate_youtube_oauth(raw: &str) -> Option<String> {
    #[derive(serde::Deserialize, serde::Serialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct OAuthInput {
        /// Google Cloud OAuth client identifier.
        client_id: String,
        /// Google Cloud OAuth client secret.
        client_secret: String,
    }
    let parsed: OAuthInput = serde_json::from_str(raw).ok()?;
    let id = parsed.client_id.as_str();
    let secret = parsed.client_secret.as_str();
    let prefix = id.strip_suffix(GOOGLE_CLIENT_SUFFIX)?;
    let valid_id = !prefix.is_empty()
        && id.len() <= MAX_OAUTH_FIELD
        && prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    let valid_secret = !secret.is_empty()
        && secret.len() <= MAX_OAUTH_FIELD
        && secret
            .bytes()
            .all(|b| matches!(b, b'!'..=b'~') && b != b'"' && b != b'\\');
    if !valid_id || !valid_secret {
        return None;
    }
    serde_json::to_string(&parsed).ok()
}

/// Decode one canonical hex value and authenticate before parsing a credential.
fn open(key: &[u8], body: &[u8], kind: PayloadKind) -> Option<String> {
    let hex = std::str::from_utf8(body.strip_prefix(b"box=")?).ok()?;
    if key.len() != 32 || !hex.is_ascii() || hex.len() % 2 != 0 || hex.len() > kind.max_hex() {
        return None;
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i.checked_add(2)?)?, 16).ok())
        .collect::<Option<Vec<_>>>()?;
    let (nonce, sealed) = bytes.split_at_checked(12)?;
    let (text, tag) = sealed.split_at_checked(sealed.len().checked_sub(16)?)?;
    let plaintext = String::from_utf8(
        decrypt_aead(Cipher::aes_256_gcm(), key, Some(nonce), b"", text, tag).ok()?,
    )
    .ok()?;
    match kind {
        PayloadKind::GitHubToken => validate_github_token(plaintext),
        PayloadKind::YouTubeOAuth => validate_youtube_oauth(&plaintext),
    }
}

/// At most one request per connection. Reject ambiguous framing and off-origin submissions.
fn request(stream: &mut impl Read, page: &Page<'_>) -> Option<(String, Option<String>)> {
    let mut raw = Vec::new();
    while raw.len() < 8192 && !raw.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).ok()?;
        raw.extend(byte);
    }
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    if !req.parse(&raw).ok()?.is_complete() {
        return None;
    }
    let header = |name: &str| {
        let mut items = req
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case(name));
        let first = std::str::from_utf8(items.next()?.value).ok()?;
        items.next().is_none().then_some(first)
    };
    if header("host")? != page.authority
        || req
            .headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"))
    {
        return None;
    }
    let (kind, body, token) = match (req.method?, req.path?) {
        ("GET", "/") => ("text/html", page.html, None),
        ("GET", "/phone.js") => ("text/javascript", page.script, None),
        ("GET", "/favicon.ico") => ("text/plain", "", None),
        ("POST", "/pair")
            if header("origin")? == format!("http://{}", page.authority)
                && header("content-type")?.split(';').next()?
                    == "application/x-www-form-urlencoded"
                && header("hx-request")? == "true" =>
        {
            let size = header("content-length")?.parse::<usize>().ok()?;
            if size > page.kind.max_body() {
                return None;
            }
            let mut payload = vec![0; size];
            stream.read_exact(&mut payload).ok()?;
            ("text/plain", "", Some(open(page.key, &payload, page.kind)?))
        }
        _ => return None,
    };
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; connect-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'none'; form-action 'none'; base-uri 'none'\r\n\r\n{body}",
        body.len()
    );
    Some((response, token))
}

/// Sleep only on this dedicated socket worker. Recheck foreground ownership before delivery.
#[expect(
    clippy::disallowed_methods,
    reason = "Monotonic deadline at the network boundary"
)]
fn serve(
    local: Ipv4Addr,
    prefix: u8,
    page: &Page<'_>,
    mut active: impl FnMut() -> bool,
) -> Option<String> {
    if !local.is_private() || !(8..=30).contains(&prefix) {
        return None;
    }
    let server = TcpListener::bind((local, 8766)).ok()?;
    server.set_nonblocking(true).ok()?;
    let end = Instant::now().checked_add(Duration::from_secs(300))?;
    let mut failures = 0_u8;
    while failures < 5 && Instant::now() < end && active() {
        match server.accept() {
            Ok((socket, SocketAddr::V4(peer))) if nearby(local, prefix, *peer.ip()) => {
                socket.set_nonblocking(false).ok()?;
                let mut connection = Connection {
                    socket,
                    deadline: end.min(Instant::now().checked_add(Duration::from_secs(4))?),
                };
                let parsed = request(&mut std::io::BufReader::new(&mut connection), page);
                if !active() || Instant::now() >= end {
                    return None;
                }
                if let Some((response, token)) = parsed {
                    let _ = connection.write_all(response.as_bytes());
                    if token.is_some() {
                        return token;
                    }
                } else {
                    failures = failures.saturating_add(1);
                    let _ = connection.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
                }
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(_) => break,
        }
    }
    None
}

/// Bundled JNI inputs for one encrypted LAN phone handoff.
#[cfg(target_os = "android")]
struct HandoffArgs<'local> {
    /// Host object exposing `active(long): boolean`.
    host: jni::objects::JObject<'local>,
    /// Private LAN IPv4 address string.
    address: jni::objects::JString<'local>,
    /// IPv4 subnet prefix length.
    prefix: i32,
    /// Ephemeral 32-byte AES-256 key.
    key: jni::objects::JByteArray<'local>,
    /// Translated phone HTML page.
    html: jni::objects::JString<'local>,
    /// Bundled `phone.js` script.
    script: jni::objects::JString<'local>,
    /// Foreground lifecycle ticket.
    ticket: i64,
    /// Expected payload schema.
    kind: PayloadKind,
}

/// Shared Android JNI driver for one encrypted LAN phone handoff.
#[cfg(target_os = "android")]
fn run_phone_handoff<'local>(
    mut unowned: jni::EnvUnowned<'local>,
    args: HandoffArgs<'local>,
) -> jni::sys::jstring {
    use jni::{
        jni_sig, jni_str,
        objects::{JString, JValue},
    };
    unowned
        .with_env(|env| -> jni::errors::Result<_> {
            let key = env.convert_byte_array(&args.key)?;
            let address = args.address.to_string();
            let page = Page {
                authority: format!("{address}:8766"),
                html: &args.html.to_string(),
                script: &args.script.to_string(),
                key: &key,
                kind: args.kind,
            };
            let value = address.parse().ok().and_then(|local| {
                serve(local, u8::try_from(args.prefix).ok()?, &page, || {
                    env.call_method(
                        &args.host,
                        jni_str!("active"),
                        jni_sig!("(J)Z"),
                        &[JValue::Long(args.ticket)],
                    )
                    .and_then(jni::objects::JValueOwned::z)
                    .unwrap_or(false)
                })
            });
            Ok(JString::from_str(env, value.unwrap_or_default())?.into_raw())
        })
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// The JVM owns the lifecycle and the translated page. No token travels in a URL.
#[cfg(target_os = "android")]
#[expect(unsafe_code, reason = "JNI entry point on the TV pairing worker")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_TvUpdate_phone<'local>(
    unowned: jni::EnvUnowned<'local>,
    host: jni::objects::JObject<'local>,
    address: jni::objects::JString<'local>,
    prefix: i32,
    key: jni::objects::JByteArray<'local>,
    html: jni::objects::JString<'local>,
    script: jni::objects::JString<'local>,
    ticket: i64,
) -> jni::sys::jstring {
    run_phone_handoff(
        unowned,
        HandoffArgs {
            host,
            address,
            prefix,
            key,
            html,
            script,
            ticket,
            kind: PayloadKind::GitHubToken,
        },
    )
}

/// Receive a user-supplied Google Cloud OAuth Client ID and Client Secret over the local QR handoff.
#[cfg(target_os = "android")]
#[expect(
    unsafe_code,
    reason = "JNI entry point on the TV YouTube OAuth setup worker"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_YouTubePhoneSetup_phone<'local>(
    unowned: jni::EnvUnowned<'local>,
    host: jni::objects::JObject<'local>,
    address: jni::objects::JString<'local>,
    prefix: i32,
    key: jni::objects::JByteArray<'local>,
    html: jni::objects::JString<'local>,
    script: jni::objects::JString<'local>,
    ticket: i64,
) -> jni::sys::jstring {
    run_phone_handoff(
        unowned,
        HandoffArgs {
            host,
            address,
            prefix,
            key,
            html,
            script,
            ticket,
            kind: PayloadKind::YouTubeOAuth,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a `box=<hex>` form body encrypted with AES-256-GCM.
    fn seal(key: &[u8], plaintext: &str) -> String {
        let nonce = [5; 12];
        let mut tag = [0; 16];
        let sealed = openssl::symm::encrypt_aead(
            Cipher::aes_256_gcm(),
            key,
            Some(&nonce),
            b"",
            plaintext.as_bytes(),
            &mut tag,
        )
        .unwrap();
        let mut body = String::from("box=");
        for byte in nonce.into_iter().chain(sealed).chain(tag) {
            std::fmt::Write::write_fmt(&mut body, format_args!("{byte:02x}")).unwrap();
        }
        body
    }

    #[test]
    fn no_public_listener() {
        let page = Page {
            authority: "example".into(),
            html: "",
            script: "",
            key: &[],
            kind: PayloadKind::GitHubToken,
        };
        assert_eq!(serve(Ipv4Addr::LOCALHOST, 24, &page, || false), None);
    }

    #[test]
    fn ciphertext_requires_the_qr_key_and_matching_origin() {
        let key = [7; 32];
        let token = format!("github_pat_{}", "z".repeat(32));
        let body = seal(&key, &token);
        assert!(open(&[8; 32], body.as_bytes(), PayloadKind::GitHubToken).is_none());
        assert!(open(&key, token.as_bytes(), PayloadKind::GitHubToken).is_none());
        let page = Page {
            authority: "192.168.1.2:8766".into(),
            html: "",
            script: "",
            key: &key,
            kind: PayloadKind::GitHubToken,
        };
        let wire = format!(
            "POST /pair HTTP/1.1\r\nHost: {}\r\nOrigin: http://{}\r\nHX-Request: true\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
            page.authority,
            page.authority,
            body.len()
        );
        assert_eq!(
            request(&mut wire.as_bytes(), &page).and_then(|(_, t)| t),
            Some(token)
        );
        for altered in [
            wire.replace("Origin: http://", "Origin: http://other."),
            wire.replace("HX-Request: true", ""),
            wire.replace("Host:", "Host: other\r\nHost:"),
            wire.replace("Content-Length:", "Content-Length: 2048\r\nContent-Length:"),
        ] {
            assert!(request(&mut altered.as_bytes(), &page).is_none());
        }
    }

    /// Decrypt and strictly validate a user-supplied Google Cloud OAuth client fallback payload.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn decrypts_and_validates_youtube_oauth_fallback_payload() {
        let key = [9; 32];
        let valid = r#"{"clientId":"12345-abc_def.apps.googleusercontent.com","clientSecret":"GOCSPX-secret_value-123"}"#;
        let body = seal(&key, valid);
        assert_eq!(
            open(&key, body.as_bytes(), PayloadKind::YouTubeOAuth).as_deref(),
            Some(valid)
        );
        assert!(open(&[1; 32], body.as_bytes(), PayloadKind::YouTubeOAuth).is_none());
        assert!(open(&key, body.as_bytes(), PayloadKind::GitHubToken).is_none());

        for bad in [
            r#"{"clientId":"not-google.example","clientSecret":"GOCSPX-ok"}"#,
            r#"{"clientId":".apps.googleusercontent.com","clientSecret":"GOCSPX-ok"}"#,
            r#"{"clientId":"123.apps.googleusercontent.com","clientSecret":""}"#,
            r#"{"clientId":"123.apps.googleusercontent.com","clientSecret":"bad secret"}"#,
            r#"{"clientId":"123.apps.googleusercontent.com","clientSecret":"ok","extra":1}"#,
        ] {
            let sealed = seal(&key, bad);
            assert!(
                open(&key, sealed.as_bytes(), PayloadKind::YouTubeOAuth).is_none(),
                "unexpectedly accepted {bad}"
            );
        }
    }
}
