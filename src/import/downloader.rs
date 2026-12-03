//! Downloading videos with yt-dlp (Phase 2).
//!
//! The download job and `download:missing` share [`run_download`]: create
//! (or reuse) an [`ImportRun`], guard the disk, run yt-dlp with the
//! archive format selection, then link the produced file through
//! [`engine::import_video_file`].
//!
//! Two decisions from the Phase 0/Phase 2 deferrals, recorded in
//! `IDEAL-NOTES.md`:
//! - No `--download-archive`: the `VideoFile` rows are the idempotency
//!   ledger. `download:missing` only queues videos without files, and a
//!   lost database is recovered by filesystem re-import, not by an
//!   archive file that can drift from the database.
//! - `.part` files resume, never deleted: yt-dlp runs with `--continue`
//!   (as PHP did), so a retry after a transient failure resumes the
//!   partial file instead of re-downloading it. The disk-space guard
//!   subtracts existing `.part` bytes from the estimate.

use std::path::{Path, PathBuf};
use std::time::Duration;

use laravel::model::{create, update};
use laravel::process::{Process, ProcessTimedOut};
use serde_json::Value;
use thiserror::Error;

use crate::config::mytube::MyTube;
use crate::import::engine;
use crate::import::filesystem::{self, ScannedFile};
use crate::models::{ImportRun, ImportRunKind, ImportRunStatus, Video, VideoFile};

/// Archive format selection from the yt-dlp archive workflow: prefer
/// H.264 video + AAC audio for browser playback, fall back to best MP4,
/// then best of anything.
pub const DOWNLOAD_FORMAT: &str = "bv*[vcodec^=avc1]+ba[acodec^=mp4a]/b[ext=mp4]/bv*+ba/b";

/// One download attempt may run up to an hour, matching PHP's
/// `DownloadVideo::$timeout` (3600s).
pub const DOWNLOAD_TIMEOUT_SECS: u64 = 3600;

/// Estimated size for a video whose metadata carries no `filesize` or
/// `filesize_approx` (512 MiB): the disk-space guard needs a number, and
/// refusing unknown-size videos outright would break legitimate
/// downloads.
pub const DEFAULT_ESTIMATED_SIZE_BYTES: u64 = 512 * 1024 * 1024;

/// What a download can fail with. [`DownloadError::is_permanent`]
/// separates failures a retry cannot fix (bad link, full disk, missing
/// binary, yt-dlp succeeding without a file) from transient ones.
#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("video has no usable source link")]
    NoSourceLink,
    #[error("not enough disk space in {dir}: need {needed} but only {available} free", dir = .dir.display(), needed = format_bytes(*needed), available = format_bytes(*available))]
    DiskFull { dir: PathBuf, needed: u64, available: u64 },
    #[error("yt-dlp binary not found: {0}")]
    BinaryMissing(String),
    #[error("yt-dlp failed (exit {code}): {stderr}")]
    CommandFailed { code: i32, stderr: String },
    #[error("yt-dlp timed out after {0} seconds")]
    TimedOut(u64),
    #[error("yt-dlp succeeded but produced no file for {0}")]
    NoFileProduced(String),
    #[error("failed to run yt-dlp: {0}")]
    ProcessFailed(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

impl DownloadError {
    /// True when retrying the job cannot help: the operator must fix the
    /// cause (free disk, fix the link) and retry the failed job by hand.
    pub fn is_permanent(&self) -> bool {
        matches!(
            self,
            Self::NoSourceLink | Self::DiskFull { .. } | Self::BinaryMissing(_) | Self::NoFileProduced(_)
        )
    }
}

impl From<laravel::Error> for DownloadError {
    fn from(error: laravel::Error) -> Self {
        DownloadError::Other(error.to_string())
    }
}

/// Public URL of the video on its source platform, or the internal uuid
/// when the source has no link. Used as the [`ImportRun`] subject and the
/// [`ImportError`] subject so a failure can be retried by URL.
pub fn subject(video: &Video) -> String {
    video
        .source_type
        .video_link(&video.external_id, None)
        .unwrap_or_else(|| video.uuid.to_string())
}

/// Estimated download size in bytes: the stored metadata's `filesize`,
/// else `filesize_approx`, else [`DEFAULT_ESTIMATED_SIZE_BYTES`].
pub fn estimate_bytes(video: &Video) -> u64 {
    video
        .metadata
        .as_ref()
        .and_then(|meta| {
            meta.get("filesize")
                .and_then(Value::as_i64)
                .filter(|n| *n > 0)
                .or_else(|| meta.get("filesize_approx").and_then(Value::as_i64).filter(|n| *n > 0))
        })
        .map(|n| n as u64)
        .unwrap_or(DEFAULT_ESTIMATED_SIZE_BYTES)
}

/// Bytes already on disk in `.part` files for this video under `dir`
/// (recursive): a resumed download only needs the remainder.
pub fn partial_bytes(dir: &Path, external_id: &str) -> u64 {
    let mut total = 0;
    collect_partials(dir, external_id, &mut total);
    total
}

fn collect_partials(dir: &Path, external_id: &str, total: &mut u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_partials(&path, external_id, total);
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.ends_with(".part") && name.contains(external_id) {
            *total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
}

/// Free bytes available to unprivileged processes on `dir`'s filesystem.
pub fn available_bytes(dir: &Path) -> std::io::Result<u64> {
    let cstr = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "path contains NUL"))?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let ret = unsafe { libc::statvfs(cstr.as_ptr(), &mut stat) };
    if ret != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}

/// Refuse when `dir`'s filesystem cannot fit `needed` more bytes.
pub fn ensure_disk_space(dir: &Path, needed: u64) -> Result<(), DownloadError> {
    let available = available_bytes(dir)?;
    if available < needed {
        return Err(DownloadError::DiskFull {
            dir: dir.to_path_buf(),
            needed,
            available,
        });
    }
    Ok(())
}

/// Human-readable byte count for guard errors (`1.2 GB`, `512.0 MB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Create the `Pending` [`ImportRun`] a download reports against. The run
/// is created at dispatch time so a queued download is visible before the
/// worker picks it up.
pub async fn create_run(video: &Video) -> laravel::Result<ImportRun> {
    create!(ImportRun {
        kind: ImportRunKind::Download,
        source_type: Some(video.source_type),
        subject: subject(video),
        status: ImportRunStatus::Pending,
        ..
    })
    .await
}

/// Run one download end to end against run `run_id`: mark it `Running`,
/// guard the disk, download, link the file, then mark it `Done` and clear
/// any recorded failure. On error the run is marked `Failed` and the
/// failure recorded as an [`ImportError`]; returns `true` when a file was
/// downloaded, `false` when the video already had one.
pub async fn run_download(video: Video, dir: &Path, run_id: i64, config: &MyTube) -> Result<bool, DownloadError> {
    let mut run = match ImportRun::query().filter(ImportRun::id.eq(run_id)).first().await? {
        Some(run) => run,
        // The run was deleted after dispatch; report against a fresh one.
        None => create_run(&video).await?,
    };
    update!(run {
        status: ImportRunStatus::Running
    })
    .await?;

    match execute(video.clone(), dir, config).await {
        Ok(downloaded) => {
            engine::clear_error(video.source_type, &subject(&video)).await?;
            update!(run {
                status: ImportRunStatus::Done,
                items_imported: i64::from(downloaded),
                finished_at: laravel::now(),
            })
            .await?;
            Ok(downloaded)
        }
        Err(e) => {
            fail_download(&video, run.id, &e.to_string()).await?;
            Err(e)
        }
    }
}

/// Mark a download failed: record the [`ImportError`] and finish the run
/// as `Failed` (unless it already finished). Shared by [`run_download`]'s
/// error path and the job's `failed` hook, which covers cancellations
/// where `handle` never got to record the failure itself.
pub async fn fail_download(video: &Video, run_id: i64, reason: &str) -> laravel::Result<()> {
    engine::record_error(video.source_type, &subject(video), reason).await?;
    if let Some(mut run) = ImportRun::query().filter(ImportRun::id.eq(run_id)).first().await?
        && (run.status == ImportRunStatus::Running || run.status == ImportRunStatus::Pending)
    {
        update!(run {
            status: ImportRunStatus::Failed,
            error: Some(reason.to_string()),
            finished_at: laravel::now(),
        })
        .await?;
    }
    Ok(())
}

/// Guard, download, link. Returns `false` when the video already had a
/// local file (a second dispatch racing the first).
async fn execute(video: Video, dir: &Path, config: &MyTube) -> Result<bool, DownloadError> {
    if VideoFile::query()
        .filter(VideoFile::video_id.eq(video.uuid))
        .count()
        .await?
        > 0
    {
        return Ok(false);
    }
    tokio::fs::create_dir_all(dir).await?;
    let needed = estimate_bytes(&video).saturating_sub(partial_bytes(dir, &video.external_id));
    ensure_disk_space(dir, needed)?;
    let scanned = download_video(&config.ytdl_path, dir, &video).await?;
    engine::import_video_file(video, &scanned, config).await?;
    Ok(true)
}

/// Run yt-dlp for one video with the archive invocation (format
/// selection, `--continue` resume, sidecars, archive output template)
/// and return the produced file. The process is killed on timeout or on
/// cancellation of the awaiting job, so no yt-dlp is orphaned.
pub async fn download_video(bin: &str, dir: &Path, video: &Video) -> Result<ScannedFile, DownloadError> {
    let url = video
        .source_type
        .video_link(&video.external_id, None)
        .ok_or(DownloadError::NoSourceLink)?;
    let template = format!(
        "{}/%(uploader)s/%(upload_date>%Y-%m-%d)s - %(title)s [%(id)s].%(ext)s",
        dir.display()
    );
    let args: Vec<String> = vec![
        bin.to_string(),
        "--no-warnings".into(),
        "--socket-timeout".into(),
        "60".into(),
        "-f".into(),
        DOWNLOAD_FORMAT.into(),
        "--format-sort".into(),
        "vcodec,aext".into(),
        "--merge-output-format".into(),
        "mp4".into(),
        "--continue".into(),
        "--write-info-json".into(),
        "--write-thumbnail".into(),
        "--mtime".into(),
        "--windows-filenames".into(),
        "-o".into(),
        template,
        url,
    ];
    let result = match Process::new(args)
        .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .run()
        .await
    {
        Ok(result) => result,
        Err(e) => {
            if e.downcast_ref::<ProcessTimedOut>().is_some() {
                return Err(DownloadError::TimedOut(DOWNLOAD_TIMEOUT_SECS));
            }
            if let Some(io) = e.downcast_ref::<std::io::Error>() {
                if io.kind() == std::io::ErrorKind::NotFound {
                    return Err(DownloadError::BinaryMissing(bin.to_string()));
                }
                return Err(DownloadError::Io(std::io::Error::new(io.kind(), io.to_string())));
            }
            return Err(DownloadError::ProcessFailed(e.to_string()));
        }
    };
    if !result.successful() {
        return Err(DownloadError::CommandFailed {
            code: result.exit_code().unwrap_or(-1),
            stderr: truncate_stderr(&result.error_output()),
        });
    }
    find_downloaded_file(dir, video).ok_or_else(|| DownloadError::NoFileProduced(video.external_id.clone()))
}

/// The downloaded file for this video: scan the download dir (recursive,
/// the `-o` template nests under the uploader) and take the newest match.
fn find_downloaded_file(dir: &Path, video: &Video) -> Option<ScannedFile> {
    let mut found = filesystem::scan_directory(dir, &[], Some(video.source_type));
    found.retain(|f| f.external_id == video.external_id);
    found
        .into_iter()
        .max_by_key(|f| std::fs::metadata(&f.path).and_then(|m| m.modified()).ok())
}

/// First line of stderr, capped — enough to diagnose a failed download
/// without flooding the import error.
fn truncate_stderr(stderr: &str) -> String {
    let first = stderr.lines().next().unwrap_or("").trim();
    const MAX: usize = 2048;
    if first.len() > MAX {
        format!("{}…", &first[..MAX])
    } else {
        first.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(1245997), "1.2 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }
}
