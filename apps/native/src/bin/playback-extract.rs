//! App-owned extraction launcher; keep library OAuth configuration out of yt-dlp's environment.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

use std::process::{Command, ExitCode};

/// Forward mpv's extraction arguments without a shell or inherited OAuth secrets.
fn main() -> ExitCode {
    let Ok(executable) = std::env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let Some(runtime) = executable.parent() else {
        return ExitCode::FAILURE;
    };
    let mut command = Command::new(runtime.join("yt-dlp"));
    let _ = command
        .args(std::env::args_os().skip(1))
        .env_remove("YAAI_YOUTUBE_CLIENT_ID")
        .env_remove("YAAI_YOUTUBE_CLIENT_SECRET");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        let _ = command.exec(); // A successful exec replaces this launcher, preserving mpv's child ownership.
        ExitCode::FAILURE
    }
    #[cfg(not(unix))]
    {
        command.status().map_or(ExitCode::FAILURE, |status| {
            if status.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        })
    }
}
