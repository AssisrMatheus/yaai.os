//! Observe and steer one mpv session through its JSON IPC socket.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Observation id for the playback position.
const POSITION_ID: u64 = 1;
/// Observation id for the media duration.
const DURATION_ID: u64 = 2;
/// Upper bound on one pending IPC line; mpv's events here are far shorter.
const LINE_LIMIT: usize = 64 * 1024;
/// A stalled player must not block the worker on a command write.
const WRITE_LIMIT: Duration = Duration::from_secs(1);
/// Concurrent sessions per process; each takes the first free directory name.
const CREATE_ATTEMPTS: u32 = 16;

/// A property change the session reacts to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Event {
    /// Confirmed playback position in seconds.
    Position(f64),
    /// Media duration in seconds.
    Duration(f64),
}

/// A private, owner-only directory holding the session socket; removed on drop.
#[derive(Debug)]
pub(super) struct Endpoint {
    /// Directory created for this session only.
    directory: PathBuf,
}

impl Endpoint {
    /// Create a fresh private directory for one session's socket.
    ///
    /// # Errors
    /// Returns the I/O error when no fresh directory can be created, or `Unsupported` off Unix.
    pub(super) fn create() -> io::Result<Self> {
        let mut last = io::Error::from(io::ErrorKind::AlreadyExists);
        for session in 0..CREATE_ATTEMPTS {
            let directory =
                std::env::temp_dir().join(format!("yaai-mpv-{}-{session}", std::process::id()));
            match private_directory(&directory) {
                Ok(()) => return Ok(Self { directory }),
                Err(error) => last = error,
            }
        }
        Err(last)
    }

    /// The socket path inside the private directory.
    fn socket(&self) -> PathBuf {
        self.directory.join("mpv.sock")
    }

    /// The player argument that serves IPC on this endpoint.
    pub(super) fn argument(&self) -> OsString {
        let mut argument = OsString::from("--input-ipc-server=");
        argument.push(self.socket());
        argument
    }

    /// Connect to the player once its socket exists and subscribe to position and duration.
    pub(super) fn connect(&self) -> Option<Connection> {
        let stream = connect(&self.socket())?;
        let mut connection = Connection::new(stream).ok()?;
        connection
            .send(&serde_json::json!({"command": ["observe_property", POSITION_ID, "time-pos"]}))
            .and_then(|()| {
                connection.send(
                    &serde_json::json!({"command": ["observe_property", DURATION_ID, "duration"]}),
                )
            })
            .ok()?;
        Some(connection)
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        // Drop has no error channel; a leftover owner-only directory in the temp dir is harmless.
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// Create a directory only the current user can enter; fails if the path exists.
#[cfg(unix)]
fn private_directory(path: &std::path::Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

/// IPC sockets are only implemented for Unix; playback continues without them elsewhere.
#[cfg(not(unix))]
fn private_directory(_: &std::path::Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// The stream type serving mpv IPC on this platform.
#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;

/// Connect to an existing socket, if the player has created it yet.
#[cfg(unix)]
fn connect(path: &std::path::Path) -> Option<Stream> {
    Stream::connect(path).ok()
}

/// No IPC stream exists off Unix.
#[cfg(not(unix))]
type Stream = std::net::TcpStream;

/// IPC sockets are only implemented for Unix.
#[cfg(not(unix))]
fn connect(_: &std::path::Path) -> Option<Stream> {
    None
}

/// One connected IPC stream with its partial-line buffer.
#[derive(Debug)]
pub(super) struct Connection {
    /// Connected socket.
    stream: Stream,
    /// Bytes after the last complete line.
    pending: Vec<u8>,
}

impl Connection {
    /// Wrap a connected stream and bound its writes.
    pub(super) fn new(stream: Stream) -> io::Result<Self> {
        stream.set_write_timeout(Some(WRITE_LIMIT))?;
        Ok(Self {
            stream,
            pending: Vec::new(),
        })
    }

    /// Write one JSON command line.
    fn send(&mut self, command: &serde_json::Value) -> io::Result<()> {
        let mut line = serde_json::to_vec(command)?;
        line.push(b'\n');
        self.stream.write_all(&line)
    }

    /// Seek to an absolute position in seconds.
    ///
    /// # Errors
    /// Returns the write error; the caller then abandons the connection.
    pub(super) fn seek(&mut self, seconds: f64) -> io::Result<()> {
        self.send(&serde_json::json!({"command": ["seek", seconds, "absolute"]}))
    }

    /// Wait up to `wait` for data and append the events of every complete line.
    ///
    /// # Errors
    /// Returns an error when the player closed the socket, a line exceeds its bound, or reading fails.
    pub(super) fn poll(&mut self, wait: Duration, events: &mut Vec<Event>) -> io::Result<()> {
        self.stream
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        let mut chunk = [0_u8; 8192];
        match self.stream.read(&mut chunk) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(read) => self
                .pending
                .extend_from_slice(chunk.get(..read).unwrap_or_default()),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error),
        }
        while let Some(end) = self.pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            events.extend(parse(&line));
        }
        if self.pending.len() > LINE_LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}

/// Accept only finite, non-negative position and duration changes; ignore everything else.
fn parse(line: &[u8]) -> Option<Event> {
    let value: serde_json::Value = serde_json::from_slice(line).ok()?;
    if value.get("event")?.as_str()? != "property-change" {
        return None;
    }
    let seconds = value
        .get("data")?
        .as_f64()
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)?;
    match value.get("id")?.as_u64()? {
        POSITION_ID => Some(Event::Position(seconds)),
        DURATION_ID => Some(Event::Duration(seconds)),
        _ => None,
    }
}

#[cfg(all(test, unix))]
mod tests {
    //! The IPC framing against a local socket pair standing in for mpv.
    use super::*;
    use io::BufRead;

    /// Split lines across reads yield only valid position and duration events.
    #[test]
    fn reads_property_changes_across_partial_lines() {
        let (player, ours) = Stream::pair().unwrap();
        let mut connection = Connection::new(ours).unwrap();
        let mut player_writer = player.try_clone().unwrap();
        player_writer
            .write_all(
                concat!(
                    r#"{"event":"property-change","id":2,"name":"duration","data":600.5}"#,
                    "\n",
                    r#"{"request_id":0,"error":"success"}"#,
                    "\n",
                    r#"{"event":"property-change","id":1,"name":"time-pos","data":null}"#,
                    "\n",
                    r#"{"event":"property-change","id":1,"name":"time-pos","data":-1}"#,
                    "\n",
                    r#"{"event":"property-change","id":1,"name":"time-pos","da"#,
                )
                .as_bytes(),
            )
            .unwrap();
        let mut events = Vec::new();
        connection
            .poll(Duration::from_secs(1), &mut events)
            .unwrap();
        assert_eq!(events, [Event::Duration(600.5)]);
        player_writer.write_all(b"ta\":12.25}\n").unwrap();
        connection
            .poll(Duration::from_secs(1), &mut events)
            .unwrap();
        assert_eq!(events, [Event::Duration(600.5), Event::Position(12.25)]);

        connection
            .poll(Duration::from_millis(1), &mut events)
            .unwrap();
        connection.seek(150.0).unwrap();
        let mut command = String::new();
        let _ = io::BufReader::new(player).read_line(&mut command).unwrap();
        assert_eq!(command, "{\"command\":[\"seek\",150.0,\"absolute\"]}\n");

        drop(player_writer);
        assert!(
            connection
                .poll(Duration::from_secs(1), &mut events)
                .is_err()
        );
    }

    /// An endless line from the player ends the connection instead of growing without bound.
    #[test]
    fn bounds_pending_lines() {
        let (mut player, ours) = Stream::pair().unwrap();
        let mut connection = Connection::new(ours).unwrap();
        let mut events = Vec::new();
        let writer = std::thread::spawn(move || {
            let _ = player.write_all(&vec![b'x'; LINE_LIMIT + 8192 + 1]);
        });
        let mut outcome = Ok(());
        for _ in 0..64 {
            outcome = connection.poll(Duration::from_secs(1), &mut events);
            if outcome.is_err() {
                break;
            }
        }
        assert_eq!(outcome.unwrap_err().kind(), io::ErrorKind::InvalidData);
        drop(connection);
        writer.join().unwrap();
    }

    /// The session directory is private and removed with its endpoint.
    #[test]
    fn creates_and_removes_a_private_directory() {
        use std::os::unix::fs::PermissionsExt;
        let endpoint = Endpoint::create().unwrap();
        let directory = endpoint.directory.clone();
        let mode = std::fs::metadata(&directory).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        assert!(
            endpoint
                .argument()
                .to_string_lossy()
                .starts_with("--input-ipc-server=")
        );
        assert!(endpoint.connect().is_none());
        drop(endpoint);
        assert!(!directory.exists());
    }
}
