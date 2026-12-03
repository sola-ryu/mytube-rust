//! `DownloadVideo`: download one video's file with yt-dlp, on the
//! `download` queue.
//!
//! Mirrors PHP's `DownloadVideo` job: 1-hour timeout, no overlap for the
//! same video (PHP's `WithoutOverlapping`, here a cache lock), the
//! failure recorded as an [`ImportError`] and the run marked `Failed`.
//! Retries are cheap because downloads resume (`--continue`): a
//! transient yt-dlp failure is retried up to 3 times with backoff, while
//! permanent failures (no source link, full disk, missing binary,
//! yt-dlp succeeding without a file) fail immediately.
//!
//! The `download` queue is worked with default concurrency 1
//! (`laravel queue:work --queue=download`), so at most one download runs
//! per worker; the lock also guards against a second worker process or
//! a double dispatch. The lock lives for the job's timeout (1h); if a
//! timed-out job is cancelled mid-download the lock is only released by
//! expiry, which is the safe direction while yt-dlp shuts down.

use std::path::PathBuf;

use laravel::cache;
use laravel::config::Section;
use laravel::prelude::*;
use laravel::queue::{Attempt, IntoMiddleware, Next, Queueable, job, middleware};
use laravel::str::Uuid;

use crate::config::mytube::MyTube;
use crate::import::downloader::{self};
use crate::models::Video;

/// Cache-lock key for one video's download. Shared with the tests.
pub fn download_lock_key(video_uuid: &Uuid) -> String {
    format!("download-video:{video_uuid}")
}

#[derive(Queueable)]
pub struct DownloadVideo {
    pub video: Video,
    pub run_id: i64,
    #[serde(default)]
    pub download_dir: Option<PathBuf>,
}

impl DownloadVideo {
    /// Create the `Pending` [`ImportRun`](crate::models::ImportRun) and
    /// dispatch this job onto the `download` queue.
    pub async fn queue(video: Video, download_dir: Option<PathBuf>) -> laravel::Result<i64> {
        let run = downloader::create_run(&video).await?;
        let _ = DownloadVideo {
            video,
            run_id: run.id,
            download_dir,
        }
        .dispatch()
        .await?;
        Ok(run.id)
    }
}

#[job(queue = "download", tries = 3, backoff = [10.seconds(), 1.minutes()], timeout = 1.hours())]
impl DownloadVideo {
    fn middleware(&self) -> impl IntoMiddleware {
        without_overlapping_download(self.video.uuid)
    }

    async fn handle(self, attempt: &Attempt, config: Section<MyTube>) -> laravel::Result<()> {
        let dir = self
            .download_dir
            .clone()
            .unwrap_or_else(|| PathBuf::from(&config.download_dir));
        match downloader::run_download(self.video.clone(), &dir, self.run_id, &config).await {
            Ok(_) => Ok(()),
            Err(e) if e.is_permanent() => {
                // Retrying cannot fix these; fail permanently so the
                // operator frees disk / fixes the link and retries by hand.
                attempt.fail(laravel::Error::msg(e.to_string()));
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Backstop for cancellations (e.g. the 1h timeout killing `handle`
    /// mid-download): `run_download` never got to record the failure, so
    /// record it here. Idempotent with the error path in `run_download`.
    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        downloader::fail_download(&self.video, self.run_id, &error.to_string()).await
    }
}

/// Drop a second download of the same video instead of queueing behind
/// the first (PHP's `WithoutOverlapping(...)->dontRelease()`). A cache
/// failure releases the job for a later retry instead of failing it.
#[middleware]
pub async fn without_overlapping_download(attempt: &Attempt, next: Next, video_uuid: Uuid) -> laravel::Result<()> {
    let lock = match cache::lock(&download_lock_key(&video_uuid), 1.hours()) {
        Ok(lock) => lock,
        Err(_) => {
            attempt.release(30.seconds());
            return Ok(());
        }
    };
    match lock.acquire().await {
        Ok(true) => {
            let result = next.run().await;
            let _ = lock.release().await;
            result
        }
        Ok(false) => {
            attempt.delete();
            Ok(())
        }
        Err(_) => {
            attempt.release(30.seconds());
            Ok(())
        }
    }
}
