//! Capture from the local 4K X. spec: docs/tooling/elgato.tool.md
use clap::Parser;
use std::{
    fs,
    io::{self, Write},
    num::NonZeroU32,
    path::Path,
    process::{Command, ExitCode},
};

/// Save an Elgato 4K X still, video with audio or stereo audio on Linux.
#[derive(Parser)]
#[command(
    after_help = "Exit: 0 saved/help, 2 invalid input, 1 capture failure.\nExample: bin/elgato /tmp/clip.mp4 --seconds 10"
)]
struct Args {
    /// New output file (.png, .mp4 or .wav).
    path: String,
    /// Recording duration in seconds (default 5 for MP4 and WAV).
    #[arg(long)]
    seconds: Option<NonZeroU32>,
    /// Encode MP4 with NVIDIA hardware.
    #[arg(long)]
    nvenc: bool,
    /// Capture a known HDR10 source at 4K30 using HEVC NVENC (MP4 only).
    #[arg(long)]
    hdr10: bool,
    /// Print the saved path as JSON.
    #[arg(long)]
    json: bool,
}

/// The extension determines which inputs to open.
#[derive(Clone, Copy)]
enum Capture {
    /// One video frame.
    Still,
    /// Video and stereo sound.
    Clip,
    /// Stereo sound alone.
    Sound,
}

/// Refuse ambiguous devices instead of guessing which source to record.
fn unique<T>(mut devices: impl Iterator<Item = T>, kind: &str) -> io::Result<T> {
    match (devices.next(), devices.next()) {
        (Some(device), None) => Ok(device),
        _ => Err(io::Error::other(format!(
            "expected one Elgato 4K X {kind} input"
        ))),
    }
}

/// Resolve the capture node, skipping the UVC metadata node.
fn video() -> io::Result<std::path::PathBuf> {
    let mut devices = Vec::new();
    for entry in fs::read_dir("/dev/v4l/by-id")? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("usb-Elgato_Elgato_4K_X_") && name.ends_with("-video-index0") {
            devices.push(entry.path());
        }
    }
    unique(devices.into_iter(), "video")
}

/// Select a physical source, excluding desktop monitors.
fn audio(sources: &str) -> io::Result<&str> {
    unique(
        sources
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1))
            .filter(|name| name.starts_with("alsa_input.usb-Elgato_Elgato_4K_X_")),
        "audio",
    )
}

/// Configure only the devices needed for the requested file.
fn inputs(command: &mut Command, capture: Capture, hdr: bool) -> io::Result<()> {
    if hdr {
        let _ = command.args([
            "-f",
            "rawvideo",
            "-pixel_format",
            "p010le",
            "-video_size",
            "3840x2160",
            "-framerate",
            "30",
            "-i",
            "pipe:0",
        ]);
    } else if matches!(capture, Capture::Still | Capture::Clip) {
        let _ = command
            .args([
                "-f",
                "v4l2",
                "-input_format",
                "yuyv422",
                "-video_size",
                "1280x720",
                "-framerate",
                "60",
                "-i",
            ])
            .arg(video()?);
    }
    if matches!(capture, Capture::Sound | Capture::Clip) {
        let sources = Command::new("pactl")
            .args(["list", "short", "sources"])
            .output()?;
        if !sources.status.success() {
            return Err(io::Error::other("pactl list short sources failed"));
        }
        let _ = command.args([
            "-f",
            "pulse",
            "-sample_rate",
            "48000",
            "-channels",
            "2",
            "-i",
            audio(&String::from_utf8_lossy(&sources.stdout))?,
        ]);
    }
    Ok(())
}

/// Encode beside the destination so failed captures never publish partial files.
fn record(path: &Path, capture: Capture, args: &Args) -> io::Result<()> {
    let mut command = Command::new("ffmpeg");
    let _ = command.args([
        "-nostdin",
        "-loglevel",
        "error",
        "-xerror",
        "-abort_on",
        "empty_output+empty_output_stream",
        "-y",
    ]);
    inputs(&mut command, capture, args.hdr10)?;
    let seconds = args.seconds.map_or(5, NonZeroU32::get);
    let suffix = match capture {
        Capture::Still => {
            let _ = command.args(["-ss", "0.5", "-frames:v", "1", "-update", "1"]);
            ".png"
        }
        Capture::Clip => {
            let _ = command.args(encoder(args));
            let _ = command.args([
                "-vf",
                "setpts=PTS-STARTPTS",
                "-fps_mode",
                "cfr",
                "-c:a",
                "aac",
                "-t",
                &seconds.to_string(),
            ]);
            ".mp4"
        }
        Capture::Sound => {
            let _ = command.args(["-c:a", "pcm_s16le", "-t", &seconds.to_string()]);
            ".wav"
        }
    };
    let file = tempfile::Builder::new()
        .suffix(suffix)
        .tempfile_in(path.parent().unwrap_or(Path::new(".")))?;
    if !encode(command.arg(file.path()), args.hdr10)? || file.as_file().metadata()?.len() == 0 {
        return Err(io::Error::other("ffmpeg produced no complete capture"));
    }
    let _ = file.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}

/// Validate the request before opening hardware and report the published path.
fn run(args: &Args) -> io::Result<()> {
    let path = Path::new(&args.path);
    let capture = match path.extension().and_then(std::ffi::OsStr::to_str) {
        Some("png") if args.seconds.is_none() => Capture::Still,
        Some("mp4") => Capture::Clip,
        Some("wav") => Capture::Sound,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "use .png without --seconds, .mp4 or .wav",
            ));
        }
    };
    if path.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "choose a new output path",
        ));
    }
    if (args.nvenc || args.hdr10) && !matches!(capture, Capture::Clip) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--nvenc and --hdr10 require .mp4",
        ));
    }
    record(path, capture, args)?;
    if args.json {
        writeln!(io::stdout(), "{}", serde_json::json!({"path":args.path}))
    } else {
        writeln!(io::stdout(), "elgato {} saved", args.path)
    }
}

/// Map caller errors separately from device and encoder failures.
fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let invalid = matches!(
                error.kind(),
                io::ErrorKind::InvalidInput | io::ErrorKind::AlreadyExists
            );
            let remedy = if invalid {
                "See bin/elgato --help."
            } else {
                "Check the card, ffmpeg, pactl and output directory."
            };
            let _ = writeln!(io::stderr(), "E_CAPTURE {}: {error}. {remedy}", args.path);
            ExitCode::from(if invalid { 2 } else { 1 })
        }
    }
}

/// Keep the encoder and colour signalling together for each capture profile.
fn encoder(args: &Args) -> &'static [&'static str] {
    if args.hdr10 {
        &[
            "-c:v",
            "hevc_nvenc",
            "-profile:v",
            "main10",
            "-pix_fmt",
            "p010le",
            "-color_primaries",
            "bt2020",
            "-color_trc",
            "smpte2084",
            "-colorspace",
            "bt2020nc",
            "-tag:v",
            "hvc1",
        ]
    } else if args.nvenc {
        &["-c:v", "h264_nvenc", "-pix_fmt", "yuv420p"]
    } else {
        &[
            "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p",
        ]
    }
}

/// Bridge P010 through v4l2-ctl because `FFmpeg`'s V4L2 demuxer lacks that mapping.
fn encode(command: &mut Command, hdr: bool) -> io::Result<bool> {
    if !hdr {
        return Ok(command.status()?.success());
    }
    let device = video()?;
    let configured = Command::new("v4l2-ctl")
        .arg("--device")
        .arg(&device)
        .args([
            "--set-fmt-video=width=3840,height=2160,pixelformat=P010",
            "--set-parm=30",
        ])
        .stdout(std::process::Stdio::null())
        .status()?;
    if !configured.success() {
        return Err(io::Error::other("cannot configure 4K P010 video"));
    }
    let mut source = Command::new("v4l2-ctl")
        .arg("--device")
        .arg(device)
        .args(["--stream-mmap", "--stream-to=-", "--silent"])
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    let pipe = source
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("missing P010 stream"))?;
    let result = command.stdin(pipe).status();
    let stopped = source.try_wait()?.is_some();
    if !stopped {
        let _ = source.kill();
    }
    let _ = source.wait()?;
    Ok(result?.success() && !stopped)
}

/// Check selection without opening hardware. spec: docs/tooling/elgato.tool.md#options
#[cfg(test)]
mod tests {
    use super::*;

    /// Only explicit requests leave the software SDR profile.
    #[test]
    fn profiles() {
        let mut args = Args::parse_from(["elgato", "clip.mp4"]);
        assert!(encoder(&args).contains(&"libx264"));
        args.nvenc = true;
        assert!(encoder(&args).contains(&"h264_nvenc"));
        args.hdr10 = true;
        for required in ["hevc_nvenc", "main10", "p010le", "smpte2084", "bt2020nc"] {
            assert!(encoder(&args).contains(&required));
        }
    }

    /// Unrelated and ambiguous inputs must never become the agent's microphone.
    #[test]
    fn rejects_other_sources() {
        assert!(
            audio("1 alsa_input.microphone\n2 alsa_output.usb-Elgato_Elgato_4K_X_A.monitor")
                .is_err()
        );
        assert!(
            audio("1 alsa_input.usb-Elgato_Elgato_4K_X_A\n2 alsa_input.usb-Elgato_Elgato_4K_X_B")
                .is_err()
        );
    }
}
