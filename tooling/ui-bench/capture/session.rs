//! Run Fakeland as an external development tool on a private headless display.
//! spec: docs/tooling/ui-bench.tool.md#commands
use std::{
    ffi::OsStr,
    fs::File,
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

/// Startup is bounded even if the host cannot initialise a GPU.
const READY_ATTEMPTS: usize = 200;
/// Time between socket readiness checks.
const READY_INTERVAL: Duration = Duration::from_millis(50);

/// Private server and control socket for one execution.
#[derive(Debug)]
pub(super) struct Session {
    /// External CLI executable.
    cli: PathBuf,
    /// Child lifetime belongs to this session.
    child: Child,
    /// Private directory keeps control commands off any other session.
    runtime: tempfile::TempDir,
}

impl Session {
    /// Start a private session without inheriting the user's desktop display or opening a viewer.
    pub(super) fn start(cli: &Path, width: u32, height: u32, output: &Path) -> io::Result<Self> {
        let runtime = tempfile::tempdir()?;
        let socket = runtime.path().join("control.sock");
        let child = Command::new(cli)
            .args(["serve", "--socket"])
            .arg(&socket)
            .args([
                "--latch",
                "1ms",
                "--trace-capacity",
                "0",
                "--window-policy",
                "kiosk",
                "--output",
                &format!("{width}x{height}@60"),
            ])
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("FAKELAND_SOCKET")
            .stdout(Stdio::null())
            .stderr(File::create(output.join("compositor.log"))?)
            .spawn()?;
        let mut session = Self {
            cli: cli.to_path_buf(),
            child,
            runtime,
        };
        for _ in 0..READY_ATTEMPTS {
            if socket.exists() && session.control(["info"]).is_ok() {
                return Ok(session);
            }
            if session.child.try_wait()?.is_some() {
                break;
            }
            thread::sleep(READY_INTERVAL);
        }
        Err(io::Error::other(
            "private compositor did not start; inspect compositor.log",
        ))
    }

    /// Run one request through this session's control socket.
    pub(super) fn control<S: AsRef<OsStr>>(
        &self,
        args: impl IntoIterator<Item = S>,
    ) -> io::Result<Vec<u8>> {
        let output = Command::new(&self.cli)
            .args(["ctl", "--json", "--socket"])
            .arg(self.runtime.path().join("control.sock"))
            .args(args)
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
        Ok(output.stdout)
    }

    /// Wait for the last action to have completed before acquiring diagnostics.
    pub(super) fn settle(&self) -> io::Result<()> {
        self.control([
            "wait",
            "settled",
            "focused",
            "--quiet",
            "100ms",
            "--timeout",
            "5s",
        ])
        .map(drop)
    }

    /// Stop the isolated compositor and all of its launched clients.
    fn stop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() && self.control(["stop"]).is_err() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}
