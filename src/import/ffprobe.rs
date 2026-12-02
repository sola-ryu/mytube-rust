//! Best-effort ffprobe fallback for video file metadata.
//!
//! Sidecar data wins: the engine only calls this when a video file has no
//! sidecar `.info.json`. ffprobe is never hard-required — a missing binary
//! or a failed probe just returns `None` and the file imports without
//! dimensions/duration.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;

/// Dimensions and duration probed from a media file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileProbe {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration: Option<i64>,
}

/// Probe a file with `ffprobe -v quiet -print_format json -show_streams
/// -show_format`. Returns `None` when ffprobe is missing, times out, or
/// the file has no video stream.
pub async fn probe(path: &Path) -> Option<FileProbe> {
    let output = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new("ffprobe")
            .args(["-v", "quiet", "-print_format", "json", "-show_streams", "-show_format"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let json: Value = serde_json::from_slice(&output.stdout).ok()?;
    let mut probe = FileProbe::default();
    if let Some(streams) = json.get("streams").and_then(Value::as_array) {
        for stream in streams {
            if stream.get("codec_type").and_then(Value::as_str) == Some("video") {
                probe.width = stream.get("width").and_then(Value::as_i64);
                probe.height = stream.get("height").and_then(Value::as_i64);
                break;
            }
        }
    }
    if let Some(duration) = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<f64>().ok())
    {
        probe.duration = Some(duration.round() as i64);
    }
    if probe.width.is_none() && probe.height.is_none() && probe.duration.is_none() {
        return None;
    }
    Some(probe)
}
