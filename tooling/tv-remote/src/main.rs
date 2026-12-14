//! Paired TV commands. spec: docs/tooling/tv-remote.tool.md
use clap::Parser;
use openssl::ssl::{Ssl, SslContext, SslMethod, SslVersion};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    process::ExitCode,
    time::Duration,
};

/// Send one command to a private TV. Read its 32-digit hex session key from stdin.
#[derive(Parser)]
#[command(
    after_help = "Example: bin/tv-remote 192.168.1.10 status < session-key\nExit 0 accepted, 1 transport failure, 2 invalid input."
)]
struct Args {
    /// Private TV IPv4 address, port 8765.
    address: Ipv4Addr,
    /// Print a JSON result.
    #[arg(long)]
    json: bool,
    /// status, launch PACKAGE, install, shell input keyevent CODE or shell am start -a ACTION.
    #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
    command: Vec<String>,
}

/// Translate arguments without invoking a shell.
fn command(words: &[&str]) -> Option<String> {
    let words = words.strip_prefix(&["shell"]).unwrap_or(words);
    let line = match words {
        ["input", "keyevent", code] => match *code {
            "19" | "KEYCODE_DPAD_UP" => "up",
            "20" | "KEYCODE_DPAD_DOWN" => "down",
            "21" | "KEYCODE_DPAD_LEFT" => "left",
            "22" | "KEYCODE_DPAD_RIGHT" => "right",
            "23" | "66" | "KEYCODE_DPAD_CENTER" => "ok",
            "4" | "KEYCODE_BACK" => "back",
            "82" | "KEYCODE_MENU" => "menu",
            "85" | "KEYCODE_MEDIA_PLAY_PAUSE" => "playpause",
            _ => return None,
        }
        .to_owned(),
        ["am", "start", "-a", action] | [action] if action.starts_with("android.settings.") => {
            (*action).to_owned()
        }
        ["launch", package] => format!("launch {package}"),
        [
            name @ ("status" | "up" | "down" | "left" | "right" | "ok" | "back" | "menu"
            | "playpause" | "install"),
        ] => (*name).to_owned(),
        _ => return None,
    };
    (line.len() < 192
        && line
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._".contains(&b)))
    .then_some(line)
}

/// Authenticate both peers using a session-scoped TLS PSK. No key in argv or diagnostics.
fn send(ip: Ipv4Addr, key: [u8; 16], line: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let mut client = SslContext::builder(SslMethod::tls_client())?;
    client.set_max_proto_version(Some(SslVersion::TLS1_2))?;
    client.set_cipher_list("ECDHE-PSK-CHACHA20-POLY1305")?;
    client.set_psk_client_callback(move |_, _, identity, output| {
        identity
            .get_mut(..5)
            .ok_or_else(openssl::error::ErrorStack::get)?
            .copy_from_slice(b"yaai\0");
        output
            .get_mut(..16)
            .ok_or_else(openssl::error::ErrorStack::get)?
            .copy_from_slice(&key);
        Ok(16)
    });
    let timeout = Duration::from_secs(4);
    let socket = TcpStream::connect_timeout(&SocketAddr::from((ip, 8765)), timeout)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    let mut tls = Ssl::new(&client.build())?.connect(socket)?;
    writeln!(tls, "{line}")?;
    let mut answer = String::new();
    let _ = BufReader::new(tls.take(4096)).read_line(&mut answer)?;
    if line == "status" {
        return Ok(serde_json::from_str(&answer)?);
    }
    if answer != "accepted\n" {
        return Err("command refused".into());
    }
    Ok(json!("accepted"))
}

/// A short verdict, with a separate invalid-input status for automation.
fn main() -> ExitCode {
    let args = Args::parse();
    let mut input = String::new();
    let line = command(&args.command.iter().map(String::as_str).collect::<Vec<_>>());
    let mut key = || {
        if !args.address.is_private() || line.is_none() {
            return None;
        }
        let _ = io::stdin().lock().take(36).read_line(&mut input).ok()?;
        let hex = input.trim();
        if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        Some(u128::from_str_radix(hex, 16).ok()?.to_be_bytes())
    };
    let (result, code) = match (key(), line) {
        (Some(key), Some(line)) => match send(args.address, key, &line) {
            Ok(value) => (json!({"success":true,"result":value}), 0),
            Err(_) => (
                json!({"success":false,"error":"check foreground, command and session key"}),
                1,
            ),
        },
        _ => (
            json!({"success":false,"error":"invalid address, command or key"}),
            2,
        ),
    };
    let _ = if args.json {
        writeln!(io::stdout(), "{result}")
    } else if code == 0 {
        writeln!(
            io::stdout(),
            "tv-remote ok {}",
            result.get("result").unwrap_or(&Value::Null)
        )
    } else {
        writeln!(
            io::stderr(),
            "tv-remote failed {}",
            result.get("error").unwrap_or(&Value::Null)
        )
    };
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::command;
    #[test]
    fn translates_only_known_operations() {
        assert_eq!(
            command(&["shell", "input", "keyevent", "22"]).as_deref(),
            Some("right")
        );
        assert_eq!(
            command(&["shell", "am", "start", "-a", "android.settings.SETTINGS"]).as_deref(),
            Some("android.settings.SETTINGS")
        );
        assert!(command(&["shell", "sh"]).is_none());
        assert!(command(&["launch", "pkg\nback"]).is_none());
    }
}
