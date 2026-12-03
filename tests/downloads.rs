//! Download tests: `download:missing` and the `DownloadVideo` job.
//!
//! yt-dlp itself is faked with `process::fake` (the real binary is never
//! invoked in tests); the "downloaded" file is pre-placed in the download
//! dir, exactly where yt-dlp's `-o` template would have put it, so the
//! scan-and-link path is exercised for real.

use std::fs;
use std::path::{Path, PathBuf};

use laravel::model::update;
use laravel::process;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::json;

use app::import::downloader;
use app::jobs::DownloadVideo;
use app::jobs::download_video::download_lock_key;
use app::models::{ImportError, ImportRun, ImportRunStatus, Video, VideoFile};

const FIXTURE_ID: &str = "3U8utWFgIpA";
const FIXTURE_NAME: &str = "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA]";

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mytube-test-dl-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The fixture video, imported from the test source.
async fn fixture_video(app: &Application) -> laravel::Result<Video> {
    app.command("import:url test://video/3U8utWFgIpA")
        .await
        .assert_successful();
    Ok(Video::query()
        .filter(Video::external_id.eq(FIXTURE_ID))
        .first()
        .await?
        .unwrap())
}

/// Place the file yt-dlp would have produced, with its sidecar.
fn place_downloaded_file(dir: &Path) {
    let sub = dir.join("Alan");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join(format!("{FIXTURE_NAME}.mp4")), "fake video bytes").unwrap();
    fs::copy(
        format!("tests/fixtures/{FIXTURE_NAME}.info.json"),
        sub.join(format!("{FIXTURE_NAME}.info.json")),
    )
    .unwrap();
}

#[laravel::test]
async fn download_missing_queue_dispatches_jobs_on_download_queue(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("queue");
    let fake_queue = queue::fake();

    app.command(&format!("download:missing --queue --dir {}", dir.display()))
        .await
        .assert_successful()
        .assert_error_output_contains("Queued 1 downloads.");

    fake_queue.assert_pushed_times::<DownloadVideo>(1);
    fake_queue.assert_pushed_where::<DownloadVideo>(|job| job.queue() == "download" && job.video.uuid == video.uuid);

    let run = ImportRun::query()
        .filter(ImportRun::kind.eq(app::models::ImportRunKind::Download))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Pending);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_missing_inline_downloads_fixture_video(app: Application) -> laravel::Result<()> {
    let _video = fixture_video(&app).await?;
    let dir = test_dir("inline");
    place_downloaded_file(&dir);
    let processes = process::fake().with("yt-dlp *", "").prevent_stray_processes();

    app.command(&format!("download:missing --dir {}", dir.display()))
        .await
        .assert_successful()
        .assert_error_output_contains("downloaded (run #");

    assert_eq!(processes.ran().iter().filter(|p| p.program() == "yt-dlp").count(), 1);
    processes.assert_ran_where(|process| {
        let args = process.arguments();
        args.iter().any(|a| a == downloader::DOWNLOAD_FORMAT)
            && args.iter().any(|a| a == "--continue")
            && args.iter().any(|a| a == "--write-info-json")
            && process.timeout() == Some(1.hours().into())
    });

    assert_eq!(VideoFile::query().count().await?, 1);
    let file = VideoFile::query().first().await?.unwrap();
    assert!(file.path.ends_with(&format!("{FIXTURE_NAME}.mp4")));
    assert_eq!(file.size, Some(16));
    let run = ImportRun::query()
        .filter(ImportRun::kind.eq(app::models::ImportRunKind::Download))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);
    assert_eq!(run.items_imported, 1);
    assert_eq!(ImportError::query().count().await?, 0);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_job_links_file_and_clears_previous_error(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("job-ok");
    place_downloaded_file(&dir);
    let _processes = process::fake().with("yt-dlp *", "").prevent_stray_processes();

    // A previous failure for this video is cleared by a successful download.
    app::import::engine::record_error(video.source_type, &downloader::subject(&video), "previous failure").await?;
    assert_eq!(ImportError::query().count().await?, 1);

    let run = downloader::create_run(&video).await?;
    app.job(DownloadVideo {
        video: video.clone(),
        run_id: run.id,
        download_dir: Some(dir.clone()),
    })
    .await
    .assert_succeeded();

    assert_eq!(VideoFile::query().count().await?, 1);
    let run = ImportRun::query()
        .filter(ImportRun::id.eq(run.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);
    assert_eq!(run.items_imported, 1);
    assert_eq!(ImportError::query().count().await?, 0);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_job_records_failure_and_keeps_part_file(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("job-fail");
    let sub = dir.join("Alan");
    fs::create_dir_all(&sub).unwrap();
    // A partial download from the first attempt: resume keeps it.
    let part = sub.join(format!("{FIXTURE_NAME}.mp4.part"));
    fs::write(&part, "partial bytes").unwrap();
    let _processes = process::fake()
        .with(
            "yt-dlp *",
            process::result()
                .error_output("ERROR: Video unavailable\n")
                .exit_code(1),
        )
        .prevent_stray_processes();

    let run = downloader::create_run(&video).await?;
    app.job(DownloadVideo {
        video: video.clone(),
        run_id: run.id,
        download_dir: Some(dir.clone()),
    })
    .await
    .assert_failed();

    assert_eq!(VideoFile::query().count().await?, 0);
    assert!(part.exists(), "the .part file is kept for resume");
    let error = ImportError::query().first().await?.unwrap();
    assert!(error.reason.contains("Video unavailable"));
    let run = ImportRun::query()
        .filter(ImportRun::id.eq(run.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Failed);
    assert!(run.error.as_deref().unwrap_or_default().contains("Video unavailable"));

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_missing_refuses_when_disk_full(app: Application) -> laravel::Result<()> {
    let mut video = fixture_video(&app).await?;
    // A 1 PB estimate can never fit: the guard must refuse before
    // anything is queued or downloaded.
    update!(video {
        metadata: Some(json!({"filesize_approx": 1_000_000_000_000_000_i64})),
    })
    .await?;
    let dir = test_dir("disk-full-cmd");
    let processes = process::fake().prevent_stray_processes();

    app.command(&format!("download:missing --dir {}", dir.display()))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("not enough disk space");

    processes.assert_nothing_ran();
    assert_eq!(VideoFile::query().count().await?, 0);
    assert_eq!(
        ImportRun::query()
            .filter(ImportRun::kind.eq(app::models::ImportRunKind::Download))
            .count()
            .await?,
        0
    );

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_job_fails_permanently_when_disk_full(app: Application) -> laravel::Result<()> {
    let mut video = fixture_video(&app).await?;
    update!(video {
        metadata: Some(json!({"filesize_approx": 1_000_000_000_000_000_i64})),
    })
    .await?;
    let dir = test_dir("disk-full-job");
    let processes = process::fake().prevent_stray_processes();

    let run = downloader::create_run(&video).await?;
    app.job(DownloadVideo {
        video: video.clone(),
        run_id: run.id,
        download_dir: Some(dir.clone()),
    })
    .await
    .assert_failed();

    processes.assert_nothing_ran();
    assert_eq!(VideoFile::query().count().await?, 0);
    let error = ImportError::query().first().await?.unwrap();
    assert!(error.reason.contains("not enough disk space"));
    let run = ImportRun::query()
        .filter(ImportRun::id.eq(run.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Failed);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_job_is_dropped_when_one_is_already_running(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("overlap");
    let _processes = process::fake().prevent_stray_processes();

    // Hold the overlap lock as if another worker were downloading this video.
    let lock = laravel::cache::lock(&download_lock_key(&video.uuid), 1.hours())?;
    assert!(lock.acquire().await?);

    let run = downloader::create_run(&video).await?;
    app.job(DownloadVideo {
        video: video.clone(),
        run_id: run.id,
        download_dir: Some(dir.clone()),
    })
    .await
    .assert_deleted();

    assert_eq!(VideoFile::query().count().await?, 0);
    let run = ImportRun::query()
        .filter(ImportRun::id.eq(run.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Pending);

    lock.release().await?;
    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_missing_reports_nothing_when_all_downloaded(app: Application) -> laravel::Result<()> {
    let dir = test_dir("all-downloaded");
    fs::write(dir.join(format!("{FIXTURE_NAME}.mp4")), "fake video bytes").unwrap();
    fs::copy(
        format!("tests/fixtures/{FIXTURE_NAME}.info.json"),
        dir.join(format!("{FIXTURE_NAME}.info.json")),
    )
    .unwrap();

    app.command(&format!("import:filesystem {}", dir.display()))
        .await
        .assert_successful();
    assert_eq!(VideoFile::query().count().await?, 1);

    app.command(&format!("download:missing --dir {}", dir.display()))
        .await
        .assert_successful()
        .assert_output_contains("No videos are missing local files.");

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn download_job_skips_video_that_already_has_a_file(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("already");
    let processes = process::fake().with("yt-dlp *", "").prevent_stray_processes();

    // The video already has a file (linked by an earlier download).
    place_downloaded_file(&dir);
    app.command(&format!("download:missing --dir {}", dir.display()))
        .await
        .assert_successful();
    assert_eq!(VideoFile::query().count().await?, 1);

    let run = downloader::create_run(&video).await?;
    app.job(DownloadVideo {
        video: video.clone(),
        run_id: run.id,
        download_dir: Some(dir.clone()),
    })
    .await
    .assert_succeeded();

    // The job itself ran no yt-dlp: only the setup download above did.
    assert_eq!(processes.ran().iter().filter(|p| p.program() == "yt-dlp").count(), 1);
    assert_eq!(VideoFile::query().count().await?, 1);
    let run = ImportRun::query()
        .filter(ImportRun::id.eq(run.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);
    assert_eq!(run.items_imported, 0);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}
