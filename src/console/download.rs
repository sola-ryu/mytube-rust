//! `download:missing`: download videos that have metadata but no local
//! file. Inline by default; `--queue` dispatches `DownloadVideo` jobs
//! onto the `download` queue instead (same as PHP).
//!
//! A disk-space guard runs before any download or dispatch: the
//! backfill is refused with a clear error rather than filling the disk
//! mid-download.

use std::path::PathBuf;

use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::mytube::MyTube;
use crate::import::downloader::{self, ensure_disk_space, estimate_bytes};
use crate::jobs::DownloadVideo;
use crate::models::Video;

#[command("download:missing")]
pub async fn download_missing(
    /// Queue downloads on the `download` queue instead of running them inline.
    #[arg(long)]
    queue: bool,
    /// Download directory, overriding `YTDL_DOWNLOAD_DIR`.
    #[arg(long)]
    dir: Option<String>,
    console: &mut Console,
    config: Section<MyTube>,
) -> laravel::Result<u8> {
    let dir = dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&config.download_dir));
    let videos = Video::query().doesnt_have(Video::files).get().await?;
    if videos.is_empty() {
        console.line("No videos are missing local files.");
        return Ok(0);
    }

    let total: u64 = videos.iter().map(estimate_bytes).sum();
    tokio::fs::create_dir_all(&dir).await?;
    if let Err(e) = ensure_disk_space(&dir, total) {
        console.error(format!("Refusing to download {} videos: {e}", videos.len()));
        return Ok(1);
    }

    if queue {
        for video in &videos {
            DownloadVideo::queue(video.clone(), Some(dir.clone())).await?;
        }
        console.success(format!("Queued {} downloads.", videos.len()));
        return Ok(0);
    }

    let mut downloaded = 0;
    let mut failed = 0;
    for video in videos {
        let subject = downloader::subject(&video);
        let run = downloader::create_run(&video).await?;
        match downloader::run_download(video, &dir, run.id, &config).await {
            Ok(true) => {
                downloaded += 1;
                console.success(format!("{subject}: downloaded (run #{})", run.id));
            }
            Ok(false) => {
                console.success(format!("{subject}: already downloaded (run #{})", run.id));
            }
            Err(e) => {
                failed += 1;
                console.error(format!("{subject}: {e}"));
            }
        }
    }
    if failed > 0 {
        console.error(format!("Downloaded {downloaded} videos, {failed} failed."));
        Ok(1)
    } else {
        console.success(format!("Downloaded {downloaded} videos."));
        Ok(0)
    }
}
