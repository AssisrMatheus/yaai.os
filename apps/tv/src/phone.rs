//! One short-lived, same-subnet HTTP handoff. The QR fragment never reaches HTTP.
//! screen: docs/screens/service-pairing.screen.md#data
use crate::remote::{Connection, nearby};
use openssl::symm::{Cipher, decrypt_aead};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    time::{Duration, Instant},
};

/// The TV shows the URL only after binding succeeds.
struct Page<'a> {
    authority: String,
    html: &'a str,
    script: &'a str,
    key: &'a [u8],
}

/// Decode one canonical hex value and authenticate before parsing a credential.
fn open(key: &[u8], body: &[u8]) -> Option<String> {
    let hex = std::str::from_utf8(body.strip_prefix(b"box=")?).ok()?;
    if key.len() != 32 || !hex.is_ascii() || hex.len() % 2 != 0 || hex.len() > 1080 {
        return None;
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i.checked_add(2)?)?, 16).ok())
        .collect::<Option<Vec<_>>>()?;
    let (nonce, sealed) = bytes.split_at_checked(12)?;
    let (text, tag) = sealed.split_at_checked(sealed.len().checked_sub(16)?)?;
    let token = String::from_utf8(
        decrypt_aead(Cipher::aes_256_gcm(), key, Some(nonce), b"", text, tag).ok()?,
    )
    .ok()?;
    let suffix = token.strip_prefix("github_pat_")?;
    ((20..=501).contains(&suffix.len())
        && suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    .then_some(token)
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
            if size > 1084 {
                return None;
            }
            let mut payload = vec![0; size];
            stream.read_exact(&mut payload).ok()?;
            ("text/plain", "", Some(open(page.key, &payload)?))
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

/// The JVM owns the lifecycle and the translated page. No token travels in a URL.
#[cfg(target_os = "android")]
#[expect(unsafe_code, reason = "JNI entry point on the TV pairing worker")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_TvUpdate_phone<'local>(
    mut unowned: jni::EnvUnowned<'local>,
    host: jni::objects::JObject<'local>,
    address: jni::objects::JString<'local>,
    prefix: i32,
    key: jni::objects::JByteArray<'local>,
    html: jni::objects::JString<'local>,
    script: jni::objects::JString<'local>,
    ticket: i64,
) -> jni::sys::jstring {
    use jni::{
        jni_sig, jni_str,
        objects::{JString, JValue},
    };
    unowned
        .with_env(|env| -> jni::errors::Result<_> {
            let key = env.convert_byte_array(&key)?;
            let address = address.to_string();
            let page = Page {
                authority: format!("{address}:8766"),
                html: &html.to_string(),
                script: &script.to_string(),
                key: &key,
            };
            let value = address.parse().ok().and_then(|local| {
                serve(local, u8::try_from(prefix).ok()?, &page, || {
                    env.call_method(
                        &host,
                        jni_str!("active"),
                        jni_sig!("(J)Z"),
                        &[JValue::Long(ticket)],
                    )
                    .and_then(jni::objects::JValueOwned::z)
                    .unwrap_or(false)
                })
            });
            Ok(JString::from_str(env, value.unwrap_or_default())?.into_raw())
        })
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_public_listener() {
        let page = Page {
            authority: "example".into(),
            html: "",
            script: "",
            key: &[],
        };
        assert_eq!(serve(Ipv4Addr::LOCALHOST, 24, &page, || false), None);
    }

    #[test]
    fn ciphertext_requires_the_qr_key_and_matching_origin() {
        let key = [7; 32];
        let nonce = [5; 12];
        let mut tag = [0; 16];
        let token = format!("github_pat_{}", "z".repeat(32));
        let sealed = openssl::symm::encrypt_aead(
            Cipher::aes_256_gcm(),
            &key,
            Some(&nonce),
            b"",
            token.as_bytes(),
            &mut tag,
        );
        assert!(sealed.is_ok());
        let mut body = String::from("box=");
        for byte in nonce
            .into_iter()
            .chain(sealed.unwrap_or_default())
            .chain(tag)
        {
            assert!(std::fmt::Write::write_fmt(&mut body, format_args!("{byte:02x}")).is_ok());
        }
        assert!(open(&[8; 32], body.as_bytes()).is_none());
        assert!(open(&key, token.as_bytes()).is_none());
        let page = Page {
            authority: "192.168.1.2:8766".into(),
            html: "",
            script: "",
            key: &key,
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
}
