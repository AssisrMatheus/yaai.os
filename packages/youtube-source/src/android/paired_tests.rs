//! Test the paired TV client against an ephemeral loopback peer. No installation
//! files, provider services, host trust changes or fixture private keys.
//! spec: docs/specs/television-oauth.spec.md#device

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    thread,
    time::Duration,
};

use openssl::{
    asn1::Asn1Time,
    bn::BigNum,
    ec::{EcGroup, EcKey},
    hash::MessageDigest,
    nid::Nid,
    pkey::{PKey, Private},
    ssl::{SslAcceptor, SslMethod, SslVerifyMode, SslVersion},
    x509::{
        X509, X509NameBuilder,
        extension::{BasicConstraints, ExtendedKeyUsage, KeyUsage, SubjectAlternativeName},
    },
};
use serde_json::json;

use crate::{Response, SourceError, YouTubeClient};

/// Guard server startup, handshake and individual test socket operations.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Device reply limit, independent of the implementation.
const MAX_BODY: usize = 64 * 1024;

/// A disposable certificate and matching key, never formatted for diagnostics.
struct Identity {
    /// Public leaf or authority.
    cert: X509,
    /// Fresh signing key.
    key: PKey<Private>,
}

/// Issue a root or a leaf with exactly one purpose. The server name is an IP SAN.
fn issue(serial: u32, name: &str, issuer: Option<&Identity>) -> Identity {
    let group = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap();
    let key = PKey::from_ec_key(EcKey::generate(&group).unwrap()).unwrap();
    let mut subject = X509NameBuilder::new().unwrap();
    subject.append_entry_by_text("CN", name).unwrap();
    let subject = subject.build();
    let mut cert = X509::builder().unwrap();
    cert.set_version(2).unwrap();
    cert.set_serial_number(&BigNum::from_u32(serial).unwrap().to_asn1_integer().unwrap())
        .unwrap();
    cert.set_subject_name(&subject).unwrap();
    cert.set_pubkey(&key).unwrap();
    cert.set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    cert.set_not_after(&Asn1Time::days_from_now(1).unwrap())
        .unwrap();
    if let Some(root) = issuer {
        cert.set_issuer_name(root.cert.subject_name()).unwrap();
        let mut usage = ExtendedKeyUsage::new();
        if name == "tv" {
            let _ = usage.client_auth();
        } else {
            let _ = usage.server_auth();
            let san = SubjectAlternativeName::new()
                .ip(name)
                .build(&cert.x509v3_context(Some(&root.cert), None))
                .unwrap();
            cert.append_extension(san).unwrap();
        }
        cert.append_extension(usage.build().unwrap()).unwrap();
        cert.sign(&root.key, MessageDigest::sha256()).unwrap();
    } else {
        cert.set_issuer_name(&subject).unwrap();
        cert.append_extension(BasicConstraints::new().critical().ca().build().unwrap())
            .unwrap();
        cert.append_extension(KeyUsage::new().critical().key_cert_sign().build().unwrap())
            .unwrap();
        cert.sign(&key, MessageDigest::sha256()).unwrap();
    }
    Identity {
        cert: cert.build(),
        key,
    }
}

/// Vary one property of the paired channel at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Channel {
    /// Both peers trust this installation.
    Paired,
    /// The TV trusts a different installation.
    WrongRoot,
    /// Valid server chain but the SAN belongs to another address.
    WrongName,
    /// The client cert belongs to another installation.
    WrongClient,
    /// A correctly signed endpoint that only offers TLS 1.2.
    Legacy,
}

/// Limit accept even when the client fails before opening a socket.
fn accept(listener: TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let socket = runtime.block_on(async {
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        tokio::time::timeout(TIMEOUT, listener.accept())
            .await
            .unwrap()
            .unwrap()
            .0
            .into_std()
            .unwrap()
    });
    socket.set_nonblocking(false).unwrap();
    socket.set_read_timeout(Some(TIMEOUT)).unwrap();
    socket.set_write_timeout(Some(TIMEOUT)).unwrap();
    socket
}

/// Check the actual request, including the absence of any account bearer.
fn check_request(stream: impl Read, addr: SocketAddr, field: &str) {
    let mut reader = BufReader::new(stream.take(4096));
    let mut lines = reader.by_ref().lines();
    assert_eq!(lines.next().unwrap().unwrap(), "POST /token HTTP/1.1");
    let mut headers = Vec::new();
    for line in lines {
        let line = line.unwrap();
        if line.is_empty() {
            break;
        }
        headers.push(line.to_ascii_lowercase());
    }
    assert!(headers.contains(&format!("host: {addr}")));
    assert!(headers.contains(&"content-type: application/json".to_owned()));
    assert!(
        !headers
            .iter()
            .any(|h| h.starts_with("authorization:") || h.starts_with("cookie:"))
    );
    let len: usize = headers
        .iter()
        .find_map(|h| h.strip_prefix("content-length: "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(len < 4096);
    let mut bytes = vec![0; len];
    reader.read_exact(&mut bytes).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
        json!({"client_id":"tv-test", (field):"sample"})
    );
}

/// Create both peers against installation-specific trust stores.
fn peers(channel: Channel, addr: SocketAddr) -> (YouTubeClient, SslAcceptor, X509) {
    let root = issue(1, "home", None);
    let foreign = issue(2, "other", None);
    let server = issue(
        3,
        if channel == Channel::WrongName {
            "127.0.0.2"
        } else {
            "127.0.0.1"
        },
        Some(&root),
    );
    let tv = issue(
        4,
        "tv",
        Some(if channel == Channel::WrongClient {
            &foreign
        } else {
            &root
        }),
    );
    let trust = if channel == Channel::WrongRoot {
        &foreign
    } else {
        &root
    };
    let identity = [
        tv.cert.to_pem().unwrap(),
        tv.key.private_key_to_pem_pkcs8().unwrap(),
    ]
    .concat();
    let config = json!({
        "client_id":"tv-test", "origin":format!("https://{addr}"),
        "ca":String::from_utf8(trust.cert.to_pem().unwrap()).unwrap(),
        "identity":String::from_utf8(identity).unwrap()
    });
    let client = YouTubeClient::paired(&serde_json::to_vec(&config).unwrap()).unwrap();
    let mut tls = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).unwrap();
    tls.cert_store_mut().add_cert(root.cert).unwrap();
    tls.set_certificate(&server.cert).unwrap();
    tls.set_private_key(&server.key).unwrap();
    tls.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
    let version = if channel == Channel::Legacy {
        SslVersion::TLS1_2
    } else {
        SslVersion::TLS1_3
    };
    tls.set_min_proto_version(Some(version)).unwrap();
    tls.set_max_proto_version(Some(version)).unwrap();
    let tls = tls.build();
    (client, tls, tv.cert)
}

/// Use a complete chunked response, even when the client will reject the HTTP status.
fn reply(addr: SocketAddr, status: u16, body: &str) -> Vec<u8> {
    let mut wire = Vec::new();
    write!(wire, "HTTP/1.1 {status} Test\r\n").unwrap();
    if status == 307 {
        write!(wire, "Location: https://{addr}/other\r\n").unwrap();
    }
    wire.extend_from_slice(b"Connection: close\r\nTransfer-Encoding: chunked\r\n\r\n");
    for chunk in body.as_bytes().chunks(8192) {
        write!(wire, "{:x}\r\n", chunk.len()).unwrap();
        wire.extend_from_slice(chunk);
        wire.extend_from_slice(b"\r\n");
    }
    wire.extend_from_slice(b"0\r\n\r\n");
    wire
}

/// Accept exactly one connection and verify the identity before inspecting HTTP.
fn serve(
    listener: TcpListener,
    channel: Channel,
    tls: &SslAcceptor,
    expected: &X509,
    field: &str,
    wire: &[u8],
) {
    let addr = listener.local_addr().unwrap();
    let handshake = tls.accept(accept(listener));
    if channel != Channel::Paired {
        assert!(handshake.is_err(), "unexpected TLS success for {channel:?}");
        return;
    }
    let mut stream = handshake.unwrap();
    assert_eq!(stream.ssl().version_str(), "TLSv1.3");
    assert_eq!(&stream.ssl().peer_certificate().unwrap(), expected);
    check_request(&mut stream, addr, field);
    stream.write_all(wire).unwrap();
}

/// Fail on fixture setup errors, independently of the expected client result.
fn listen() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    (listener, addr)
}

/// A separate listener exposes any attempt to follow a redirect.
fn exchange(
    channel: Channel,
    field: &str,
    status: u16,
    body: &str,
) -> Result<Response, SourceError> {
    let ((listener, addr), (redirect, target)) = (listen(), listen());
    let (client, tls, expected) = peers(channel, addr);
    let wire = reply(target, status, body);
    let result = thread::scope(|scope| {
        let _peer = scope.spawn(move || serve(listener, channel, &tls, &expected, field, &wire));
        client.exchange(field, "sample", "unused")
    });
    assert_no_replay(&redirect);
    result
}

/// Inspect the backlog only after the exchange has finished.
fn assert_no_replay(redirect: &TcpListener) {
    redirect.set_nonblocking(true).unwrap();
    assert_eq!(
        redirect.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

/// spec: docs/specs/television-oauth.spec.md#device
#[test]
fn paired_exchange_preserves_success_and_poll_refusals() {
    for (field, status, body) in [
        (
            "refresh_token",
            200,
            r#"{"access_token":"sample","expires_in":3600}"#,
        ),
        ("device_code", 428, r#"{"error":"authorization_pending"}"#),
        ("refresh_token", 400, r#"{"error":"invalid_grant"}"#),
    ] {
        let reply = exchange(Channel::Paired, field, status, body).unwrap();
        assert_eq!(reply.status, status);
        assert_eq!(reply.body, body.as_bytes());
    }
}

/// spec: docs/specs/television-oauth.spec.md#device
#[test]
fn paired_exchange_requires_both_identities_name_and_tls_13() {
    for channel in [
        Channel::WrongRoot,
        Channel::WrongName,
        Channel::WrongClient,
        Channel::Legacy,
    ] {
        assert!(
            matches!(
                exchange(channel, "refresh_token", 200, "unused"),
                Err(SourceError::Transport)
            ),
            "{channel:?}"
        );
    }
}

/// spec: docs/specs/television-oauth.spec.md#device
#[test]
fn paired_exchange_rejects_redirect_without_replaying_grant() {
    assert!(matches!(
        exchange(Channel::Paired, "device_code", 307, ""),
        Err(SourceError::Http(307))
    ));
}

/// spec: docs/specs/television-oauth.spec.md#device
#[test]
fn paired_exchange_limits_cumulative_chunked_bytes() {
    let body = "x".repeat(MAX_BODY);
    assert_eq!(
        exchange(Channel::Paired, "device_code", 200, &body)
            .unwrap()
            .body,
        body.as_bytes()
    );
    assert!(matches!(
        exchange(Channel::Paired, "device_code", 200, &(body + "x")),
        Err(SourceError::InvalidResponse)
    ));
}
