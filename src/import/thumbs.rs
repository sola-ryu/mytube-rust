//! Minimal ffmpeg thumbnail generation (`generate:thumbs`).
//!
//! PHP `GenerateThumbnails`: ffprobe for duration, seek to 30% of the
//! duration (10s when unknown), extract one frame, and produce a 480x360
//! thumbnail plus a 1280x720 poster — PHP used Intervention Image's
//! scale + black canvas for the fit; here ffmpeg's `scale` + `pad`
//! filters do the same in a single ffmpeg call per size, with no new
//! image-processing dependency. Files land under
//! `storage/app/thumbs/generated/` and are served at `/thumbs/` by the
//! reverse proxy (see DEPLOY.md); the app itself has no media route.
//!
//! Differences from PHP, all deliberate:
//! - PHP only looked at YouTube videos. ffmpeg doesn't care about the
//!   source, so any video with a local file qualifies.
//! - PHP checked only whether the 360p file existed and then set both
//!   URLs. Each size is generated independently here, so a half-done
//!   video gets its missing size filled in instead of a poster URL
//!   pointing at a file that was never written.
//! - Duration comes from the stored file/video columns first; ffprobe
//!   runs only when both are missing, and a missing ffprobe falls back
//!   to 10s — ffprobe is never hard-required, as in the import engine.
//!   A missing *ffmpeg* is fatal for the command: nothing can be
//!   generated without it, and the error says so.

use std::path::{Path, PathBuf};
use std::time::Duration;

use laravel::process::{Process, ProcessTimedOut};
use thiserror::Error;

use crate::models::{Video, VideoFile};

/// Where generated thumbnails live, relative to the app root — the same
/// convention as `YTDL_DOWNLOAD_DIR`. In the container this is inside
/// the `mytube-data` volume, so the files survive restarts.
pub const THUMBS_DIR: &str = "storage/app/thumbs";
/// Generated thumbnails, one directory under [`THUMBS_DIR`].
pub const GENERATED_DIR: &str = "storage/app/thumbs/generated";
/// The URL prefix the reverse proxy serves [`THUMBS_DIR`] at (DEPLOY.md).
pub const URL_PREFIX: &str = "/thumbs/";

/// How long one ffmpeg frame extraction may run.
const FFMPEG_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Error)]
pub enum ThumbError {
    #[error("ffmpeg binary not found: {0}")]
    BinaryMissing(String),
    #[error("ffmpeg failed (exit {code}): {stderr}")]
    CommandFailed { code: i32, stderr: String },
    #[error("ffmpeg timed out after {0} seconds")]
    TimedOut(u64),
    #[error("failed to run ffmpeg: {0}")]
    ProcessFailed(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// What one `generate` call produced.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ThumbOutcome {
    /// A 480x360 thumbnail was written (or already existed).
    pub thumbnail: bool,
    /// A 1280x720 poster was written (or already existed).
    pub poster: bool,
}

/// The generated thumbnail/poster paths for a video uuid.
pub fn thumb_path(uuid: &str) -> PathBuf {
    PathBuf::from(GENERATED_DIR).join(format!("{uuid}@360p.jpg"))
}

/// The generated thumbnail/poster paths for a video uuid.
pub fn poster_path(uuid: &str) -> PathBuf {
    PathBuf::from(GENERATED_DIR).join(format!("{uuid}@720p.jpg"))
}

/// The public URL of a generated thumbnail (served by the proxy).
pub fn thumb_url(uuid: &str) -> String {
    format!("{URL_PREFIX}generated/{uuid}@360p.jpg")
}

/// The public URL of a generated poster (served by the proxy).
pub fn poster_url(uuid: &str) -> String {
    format!("{URL_PREFIX}generated/{uuid}@720p.jpg")
}

/// Generate the thumbnail and poster for one video from its first local
/// file, skipping any size whose file already exists. `out_dir` is the
/// directory the files are written to (the command passes
/// [`GENERATED_DIR`]; tests pass a scratch dir). The binary paths are
/// parameters so the missing-binary path is testable without faking the
/// process layer.
pub async fn generate(
    video: &Video,
    file: &VideoFile,
    out_dir: &Path,
    ffmpeg: &str,
    ffprobe: &str,
) -> Result<ThumbOutcome, ThumbError> {
    let seconds = seek_seconds(video, file, ffprobe).await;
    tokio::fs::create_dir_all(out_dir).await?;
    let thumb = generate_size(video, file, out_dir, &thumb_name(video), (480, 360), seconds, ffmpeg).await?;
    let poster = generate_size(video, file, out_dir, &poster_name(video), (1280, 720), seconds, ffmpeg).await?;
    Ok(ThumbOutcome {
        thumbnail: thumb,
        poster,
    })
}

fn thumb_name(video: &Video) -> String {
    format!("{}@360p.jpg", video.uuid)
}

fn poster_name(video: &Video) -> String {
    format!("{}@720p.jpg", video.uuid)
}

/// One size: skip when the file already exists, else extract one frame
/// at `seconds` and scale + pad it to the size with black bars (PHP's
/// Intervention `scale` + `resizeCanvas(..., '#000')`, as ffmpeg
/// filters).
async fn generate_size(
    video: &Video,
    file: &VideoFile,
    out_dir: &Path,
    name: &str,
    (width, height): (u32, u32),
    seconds: u64,
    ffmpeg: &str,
) -> Result<bool, ThumbError> {
    let out = out_dir.join(name);
    if out.is_file() {
        return Ok(true);
    }
    let filter = format!(
        "scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black"
    );
    run_ffmpeg(ffmpeg, &file.path, seconds, &filter, &out).await?;
    // ffmpeg can exit 0 without writing the file (e.g. an unreadable
    // input); the caller records it as a failure, not a success.
    if !out.is_file() {
        return Err(ThumbError::CommandFailed {
            code: 0,
            stderr: format!("ffmpeg wrote no output for video {}", video.uuid),
        });
    }
    Ok(true)
}

/// The seek position: 30% of the duration, or 10s when the duration is
/// unknown — PHP's rule, with the stored columns consulted before
/// ffprobe runs.
async fn seek_seconds(video: &Video, file: &VideoFile, ffprobe: &str) -> u64 {
    let duration = file.duration.or(video.duration).map(|d| d as f64);
    let duration = match duration {
        Some(duration) => Some(duration),
        None => probe_duration(Path::new(&file.path), ffprobe).await,
    };
    match duration {
        Some(duration) if duration > 0.0 => (duration * 0.30).floor() as u64,
        _ => 10,
    }
}

/// Duration in seconds from ffprobe, or `None` when ffprobe is missing,
/// fails, or the file has no duration — the caller falls back to 10s.
async fn probe_duration(path: &Path, ffprobe: &str) -> Option<f64> {
    let result = Process::new([
        ffprobe.to_string(),
        "-v".into(),
        "error".into(),
        "-show_entries".into(),
        "format=duration".into(),
        "-of".into(),
        "default=noprint_wrappers=1:nokey=1".into(),
        path.to_string_lossy().into_owned(),
    ])
    .run()
    .await
    .ok()?;
    if !result.successful() {
        return None;
    }
    result.output().trim().parse::<f64>().ok()
}

/// Fail fast when ffmpeg is missing, so the command reports it clearly
/// instead of failing per video.
pub async fn require_ffmpeg(ffmpeg: &str) -> Result<(), ThumbError> {
    match Process::new([ffmpeg.to_string(), "-version".to_string()]).run().await {
        Ok(result) if result.successful() => Ok(()),
        Ok(result) => Err(ThumbError::CommandFailed {
            code: result.exit_code().unwrap_or(-1),
            stderr: truncate_stderr(&result.error_output()),
        }),
        Err(e) => Err(map_process_error(e, ffmpeg)),
    }
}

/// One ffmpeg frame extraction through the framework process layer (so
/// `process::fake` can intercept it in tests), with the same
/// missing-binary mapping as the downloader and the yt-dlp source.
async fn run_ffmpeg(ffmpeg: &str, input: &str, seconds: u64, filter: &str, out: &Path) -> Result<(), ThumbError> {
    let args: Vec<String> = vec![
        ffmpeg.into(),
        "-ss".into(),
        seconds.to_string(),
        "-i".into(),
        input.into(),
        "-vframes".into(),
        "1".into(),
        "-vf".into(),
        filter.into(),
        "-y".into(),
        out.to_string_lossy().into_owned(),
    ];
    let result = match Process::new(args)
        .timeout(Duration::from_secs(FFMPEG_TIMEOUT_SECS))
        .run()
        .await
    {
        Ok(result) => result,
        Err(e) => return Err(map_process_error(e, ffmpeg)),
    };
    if !result.successful() {
        return Err(ThumbError::CommandFailed {
            code: result.exit_code().unwrap_or(-1),
            stderr: truncate_stderr(&result.error_output()),
        });
    }
    Ok(())
}

/// Map a process-layer failure to a [`ThumbError`]: a missing binary is
/// `BinaryMissing`, a timeout is `TimedOut`, anything else is
/// `ProcessFailed`. Mirrors the downloader's mapping.
fn map_process_error(e: laravel::Error, binary: &str) -> ThumbError {
    if e.downcast_ref::<ProcessTimedOut>().is_some() {
        return ThumbError::TimedOut(FFMPEG_TIMEOUT_SECS);
    }
    if let Some(io) = e.downcast_ref::<std::io::Error>() {
        if io.kind() == std::io::ErrorKind::NotFound {
            return ThumbError::BinaryMissing(binary.to_string());
        }
        return ThumbError::Io(std::io::Error::new(io.kind(), io.to_string()));
    }
    ThumbError::ProcessFailed(e.to_string())
}

/// First 2 KB of stderr, single line — enough to diagnose a failed
/// extraction without flooding the command output. Same shape as the
/// downloader's helper.
fn truncate_stderr(stderr: &str) -> String {
    let first = stderr.lines().next().unwrap_or("").trim();
    const MAX: usize = 2048;
    if first.len() > MAX {
        format!("{}…", &first[..MAX])
    } else {
        first.to_string()
    }
}
