//! One foreground Android network subscription owns the socket and its TLS key.
//! screen: docs/screens/tv-settings.screen.md#device-controls

use openssl::ssl::{Ssl, SslContext, SslMethod, SslVersion};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream},
    time::{Duration, Instant},
};

/// Authenticate both peers with a fresh 128-bit key supplied out of band.
fn context(key: [u8; 16]) -> Result<SslContext, openssl::error::ErrorStack> {
    let mut builder = SslContext::builder(SslMethod::tls_server())?;
    builder.set_min_proto_version(Some(SslVersion::TLS1_2))?;
    builder.set_max_proto_version(Some(SslVersion::TLS1_2))?;
    builder.set_cipher_list("ECDHE-PSK-CHACHA20-POLY1305")?;
    builder.set_psk_server_callback(move |_, identity, output| {
        if identity != Some(b"yaai") {
            return Ok(0);
        }
        let Some(slot) = output.get_mut(..key.len()) else {
            return Ok(0);
        };
        slot.copy_from_slice(&key);
        Ok(key.len())
    });
    Ok(builder.build())
}

/// Never admit routed private networks, the device itself or a public address.
pub(super) fn nearby(local: Ipv4Addr, prefix: u8, peer: Ipv4Addr) -> bool {
    local.is_private()
        && peer.is_private()
        && local != peer
        && (8..=30).contains(&prefix)
        && (local.to_bits() ^ peer.to_bits()).leading_zeros() >= u32::from(prefix)
}

/// One absolute deadline covers even a peer that trickles handshake bytes.
pub(super) struct Connection {
    /// Accepted on the explicitly selected interface.
    pub(super) socket: TcpStream,
    /// Monotonic deadline, including the TLS handshake.
    pub(super) deadline: Instant,
}

#[expect(
    clippy::disallowed_methods,
    reason = "Socket deadline at the I/O boundary"
)]
impl Read for Connection {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(Some(
            self.deadline
                .checked_duration_since(Instant::now())
                .ok_or(io::ErrorKind::TimedOut)?,
        ))?;
        self.socket.read(bytes)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "Socket deadline at the I/O boundary"
)]
impl Write for Connection {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.socket.set_write_timeout(Some(
            self.deadline
                .checked_duration_since(Instant::now())
                .ok_or(io::ErrorKind::TimedOut)?,
        ))?;
        self.socket.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

/// The native adapter receives only a known key, a settings action or an application identifier.
fn allowed(line: &str) -> bool {
    match line {
        "up" | "down" | "left" | "right" | "ok" | "back" | "playpause" | "menu" | "install" => true,
        _ => {
            if let Some(action) = line.strip_prefix("android.settings.") {
                return !action.is_empty()
                    && action.bytes().all(|c| c.is_ascii_uppercase() || c == b'_');
            }
            line.strip_prefix("launch ").is_some_and(|name| {
                name.contains('.')
                    && name.split('.').all(|part| {
                        part.starts_with(|c: char| c.is_ascii_alphabetic())
                            && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    })
            })
        }
    }
}

/// Read one bounded line. No connection carries a second command.
#[expect(
    clippy::disallowed_methods,
    reason = "The socket adapter starts the absolute I/O deadline"
)]
fn receive(context: &SslContext, socket: TcpStream, status: &str) -> Option<String> {
    let connection = Connection {
        socket,
        deadline: Instant::now().checked_add(Duration::from_secs(2))?,
    };
    let mut stream = Ssl::new(context).ok()?.accept(connection).ok()?;
    let mut bytes = [0; 192];
    for index in 0..bytes.len() {
        stream.read_exact(bytes.get_mut(index..=index)?).ok()?;
        if bytes.get(index) == Some(&b'\n') {
            let line = std::str::from_utf8(bytes.get(..index)?).ok()?;
            if line == "status" {
                writeln!(stream, "{status}").ok()?;
                return None;
            }
            if allowed(line) {
                stream.write_all(b"accepted\n").ok()?;
                return Some(line.to_owned());
            }
            return None;
        }
    }
    None
}

#[cfg(target_os = "android")]
mod android {
    use super::{context, nearby, receive};
    use jni::{
        EnvUnowned,
        errors::ThrowRuntimeExAndDefault,
        jni_sig, jni_str,
        objects::{JObject, JString, JValue},
    };
    use std::{
        net::{Ipv4Addr, SocketAddr, TcpListener},
        time::Duration,
    };

    /// JVM strings and callbacks stay on this worker for the subscription lifetime.
    #[expect(unsafe_code, reason = "JNI entry point for the Android LAN adapter")]
    #[unsafe(no_mangle)]
    extern "system" fn Java_os_yaai_tv_LanRemote_listen<'local>(
        mut unowned: EnvUnowned<'local>,
        host: JObject<'local>,
        address: JString<'local>,
        prefix: i32,
        secret: JString<'local>,
        ticket: i64,
        status: JString<'local>,
    ) {
        unowned
            .with_env(|env| -> jni::errors::Result<()> {
                let status = status.to_string();
                let Ok(local) = address.to_string().parse::<Ipv4Addr>() else {
                    return Ok(());
                };
                let Ok(prefix) = u8::try_from(prefix) else {
                    return Ok(());
                };
                if !local.is_private() || !(8..=30).contains(&prefix) {
                    return Ok(());
                }
                let Ok(key) = u128::from_str_radix(&secret.to_string(), 16) else {
                    return Ok(());
                };
                let Ok(tls) = context(key.to_be_bytes()) else {
                    return Ok(());
                };
                let Ok(server) = TcpListener::bind((local, 8765)) else {
                    return Ok(());
                };
                if server.set_nonblocking(true).is_err() {
                    return Ok(());
                }
                while env
                    .call_method(
                        &host,
                        jni_str!("current"),
                        jni_sig!("(J)Z"),
                        &[JValue::Long(ticket)],
                    )?
                    .z()?
                {
                    match server.accept() {
                        Ok((socket, SocketAddr::V4(peer))) if nearby(local, prefix, *peer.ip()) => {
                            if socket.set_nonblocking(false).is_err() {
                                continue;
                            }
                            if let Some(line) = receive(&tls, socket, &status) {
                                env.with_local_frame(4, |frame| -> jni::errors::Result<()> {
                                    let command = JString::from_str(frame, line)?;
                                    let _ = frame.call_method(
                                        &host,
                                        jni_str!("dispatch"),
                                        jni_sig!("(JLjava/lang/String;)V"),
                                        &[JValue::Long(ticket), JValue::Object(&command)],
                                    )?;
                                    Ok(())
                                })?;
                            }
                        }
                        Ok(_) => (),
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(75));
                        }
                        Err(_) => break,
                    }
                }
                Ok(())
            })
            .resolve::<ThrowRuntimeExAndDefault>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn only_private_neighbors_on_the_same_prefix() {
        let local = Ipv4Addr::new(192, 168, 2, 130);
        assert!(nearby(local, 25, Ipv4Addr::new(192, 168, 2, 129)));
        for peer in [
            local,
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::new(192, 168, 2, 127),
            Ipv4Addr::new(10, 0, 0, 2),
            Ipv4Addr::new(8, 8, 8, 8),
        ] {
            assert!(!nearby(local, 25, peer));
        }
        assert!(!nearby(local, 0, Ipv4Addr::new(10, 0, 0, 2)));
    }

    #[test]
    fn only_explicit_android_operations() {
        for line in [
            "ok",
            "install",
            "launch com.example.tv",
            "android.settings.APPLICATION_DEVELOPMENT_SETTINGS",
        ] {
            assert!(allowed(line));
        }
        for line in [
            "",
            "shell",
            "ok\r",
            "launch a..b",
            "android.settings.",
            "android.settings.X;id",
            "file:///x",
        ] {
            assert!(!allowed(line));
        }
    }

    #[test]
    fn only_the_paired_client_can_send_one_command() -> Result<(), Box<dyn std::error::Error>> {
        for valid in [true, false] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let address = listener.local_addr()?;
            let server = context([1; 16])?;
            let worker =
                std::thread::spawn(move || receive(&server, listener.accept().ok()?.0, "{}"));
            let mut client = SslContext::builder(SslMethod::tls_client())?;
            client.set_max_proto_version(Some(SslVersion::TLS1_2))?;
            client.set_cipher_list("ECDHE-PSK-CHACHA20-POLY1305")?;
            client.set_psk_client_callback(move |_, _, identity, key| {
                identity
                    .get_mut(..5)
                    .ok_or_else(openssl::error::ErrorStack::get)?
                    .copy_from_slice(b"yaai\0");
                key.get_mut(..16)
                    .ok_or_else(openssl::error::ErrorStack::get)?
                    .fill(u8::from(valid));
                Ok(16)
            });
            let result = Ssl::new(&client.build())?.connect(TcpStream::connect(address)?);
            if valid {
                let mut stream = result?;
                stream.write_all(b"ok\nback\n")?;
                let mut reply = [0; 9];
                stream.read_exact(&mut reply)?;
                if &reply != b"accepted\n" {
                    return Err("missing acknowledgement".into());
                }
            } else if result.is_ok() {
                return Err("unpaired client connected".into());
            }
            if worker.join().map_err(|_| "worker failed")?.as_deref() != valid.then_some("ok") {
                return Err("unexpected accepted command".into());
            }
        }
        Ok(())
    }
}
