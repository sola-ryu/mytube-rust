//! Admin pages and actions (Phase 4).
//!
//! PHP `AdminController` + `MissingFilesController` + `QueueController`,
//! rebuilt on the ideal schema: the queue page reads `ImportRun` /
//! `ImportError`, not the framework `jobs` table, and the import forms
//! post to the engine (small video imports inline, channel/playlist
//! imports queued — the same split the plan sets for the admin UI).

use std::path::{Path, PathBuf};

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::config::mytube::MyTube;
use crate::import::downloader::{ensure_disk_space, estimate_bytes};
use crate::import::engine::ImportOutcome;
use crate::import::{self, engine};
use crate::jobs::{DownloadVideo, ProcessChannelImport, ProcessPlaylistImport};
use crate::models::{
    Channel, DetectedUrl, ImportError, ImportRun, ImportRunKind, ImportRunStatus, Playlist, SourceType, User, Video,
    VideoFile, detect_twitch_url, detect_youtube_url, twitch_video_id, youtube_video_id,
};

/// The admin dashboard: archive counts, the import forms' data (recent
/// runs), and the user list. No registration page, no mail — users are
/// created with the `user:add` CLI command.
pub async fn index() -> laravel::Result<Page> {
    let video_count = Video::query().count().await?;
    let channel_count = Channel::query().count().await?;
    let playlist_count = Playlist::query().count().await?;
    let missing_count = Video::query().doesnt_have(Video::files).count().await?;
    let runs = ImportRun::query().latest(ImportRun::created_at).limit(10).get().await?;
    let users = User::query().latest(User::created_at).get().await?;

    Ok(inertia::render(
        "Admin/Index",
        props! { video_count, channel_count, playlist_count, missing_count, runs, users },
    ))
}

// ---------------------------------------------------------------------------
// Import forms
// ---------------------------------------------------------------------------

/// One URL per line (video or playlist URLs for the video/playlist forms).
#[laravel::input]
#[validate(authenticated)]
pub struct ImportUrls {
    #[validate(required)]
    urls: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ImportChannel {
    #[validate(required)]
    url: String,
    #[serde(default)]
    videos: bool,
    #[serde(default)]
    playlists: bool,
}

fn split_urls(urls: &str) -> Vec<&str> {
    urls.lines().map(str::trim).filter(|line| !line.is_empty()).collect()
}

/// PHP `AdminController::videoImport`: one video per line, imported
/// inline (the plan keeps small imports synchronous; a channel or
/// playlist import is what gets queued). A line that is not a video URL
/// gets a `Failed` run and a recorded error instead of aborting the
/// batch — the queue page is where the operator sees it.
pub async fn import_videos(
    _user: Authenticated<User>,
    config: Section<MyTube>,
    form: Valid<ImportUrls>,
) -> laravel::Result<Redirect> {
    let registry = import::registry(&config);
    let urls = split_urls(&form.urls);
    let mut imported = 0;
    for url in &urls {
        let detected = registry.detect(url);
        let source_type = detected.as_ref().map(|(source, _)| source.source_type());
        let mut run = engine::start_run(ImportRunKind::Url, source_type, url).await?;
        match detected {
            Some((_, DetectedUrl::Video(_))) => match engine::import_url(&registry, url, true).await {
                Ok(outcome) => {
                    imported += outcome.items_imported;
                    engine::finish_run(&mut run, &outcome).await?;
                }
                Err(e) => {
                    fail_run(&mut run, source_type, url, &e.to_string()).await?;
                }
            },
            Some(_) => {
                fail_run(&mut run, source_type, url, "URL is not a video URL.").await?;
            }
            None => {
                fail_run(&mut run, source_type, url, "No source recognizes this URL.").await?;
            }
        }
    }
    Ok(Redirect::back().with("status", format!("{imported} of {} videos imported.", urls.len())))
}

/// PHP `AdminController::playlistImport`: one playlist URL per line,
/// each dispatched as a `ProcessPlaylistImport` job. Lines that are not
/// playlist URLs get a `Failed` run and a recorded error.
pub async fn import_playlists(
    _user: Authenticated<User>,
    config: Section<MyTube>,
    form: Valid<ImportUrls>,
) -> laravel::Result<Redirect> {
    let registry = import::registry(&config);
    let urls = split_urls(&form.urls);
    let mut queued = 0;
    let mut rejected = 0;
    for url in &urls {
        let detected = registry.detect(url);
        let source_type = detected.as_ref().map(|(source, _)| source.source_type());
        match detected {
            Some((_, DetectedUrl::Playlist(_))) => {
                ProcessPlaylistImport::queue(url.to_string(), source_type).await?;
                queued += 1;
            }
            Some(_) => {
                let mut run = engine::start_run(ImportRunKind::Playlist, source_type, url).await?;
                fail_run(&mut run, source_type, url, "URL is not a playlist URL.").await?;
                rejected += 1;
            }
            None => {
                rejected += 1;
            }
        }
    }
    let message = if rejected > 0 {
        format!("{queued} playlist imports started, {rejected} lines not recognized — see the queue.")
    } else {
        format!("{queued} playlist imports started.")
    };
    Ok(Redirect::back().with("status", message))
}

/// PHP `AdminController::channelImport`: one channel URL, dispatched as
/// a `ProcessChannelImport` job with the form's videos/playlists flags.
pub async fn import_channels(
    _user: Authenticated<User>,
    config: Section<MyTube>,
    form: Valid<ImportChannel>,
) -> laravel::Result<Redirect> {
    let registry = import::registry(&config);
    let url = form.url.trim();
    match registry.detect(url) {
        Some((source, DetectedUrl::Channel(_))) => {
            ProcessChannelImport::queue(url.to_string(), Some(source.source_type()), form.videos, form.playlists)
                .await?;
            Ok(Redirect::back().with("status", "Channel import started."))
        }
        Some((source, _)) => {
            let mut run = engine::start_run(ImportRunKind::Channel, Some(source.source_type()), url).await?;
            fail_run(&mut run, Some(source.source_type()), url, "URL is not a channel URL.").await?;
            Ok(Redirect::back().with("status", "That URL is not a channel URL — see the queue."))
        }
        None => Ok(Redirect::back().with("status", "No source recognizes this URL.")),
    }
}

/// Finish a run `Failed` with one error and record the error for retry.
async fn fail_run(
    run: &mut ImportRun,
    source_type: Option<SourceType>,
    subject: &str,
    reason: &str,
) -> laravel::Result<()> {
    if let Some(source_type) = source_type {
        engine::record_error(source_type, subject, reason).await?;
    }
    engine::finish_run(
        run,
        &ImportOutcome {
            items_imported: 0,
            errors: 1,
        },
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Missing files
// ---------------------------------------------------------------------------

#[laravel::query]
pub struct MissingFilters {
    sort: Option<String>,
    source: Option<String>,
}

/// PHP `MissingFilesController::index`: videos with metadata but no
/// local file, newest first, with the same sort/source filters as the
/// videos index.
pub async fn missing(Query(filters): Query<MissingFilters>) -> laravel::Result<Response> {
    let mut errors: Vec<String> = Vec::new();
    let sort = filters.sort.clone().unwrap_or_else(|| "published_at".into());
    if !matches!(sort.as_str(), "published_at" | "created_at") {
        errors.push("The selected sort is invalid.".into());
    }
    if let Some(source) = &filters.source
        && SourceType::from_name(source).is_none()
    {
        errors.push("The selected source is invalid.".into());
    }
    if !errors.is_empty() {
        return Ok(redirect!(self::missing)
            .with("status", errors.join("\n"))
            .into_response());
    }

    let mut query = Video::query()
        .doesnt_have(Video::files)
        .with(Video::channel)
        .with_count(Video::files);
    if let Some(source) = &filters.source {
        // Already validated above, so this is exhaustive.
        query = query.filter(Video::source_type.eq(SourceType::from_name(source).unwrap()));
    }
    let query = match sort.as_str() {
        "created_at" => query.latest(Video::created_at),
        _ => query.latest(Video::published_at),
    };
    let videos = query.latest(Video::uuid).paginate(24).await?.with_query_string();

    let params = serde_json::json!({
        "sort": filters.sort,
        "source": filters.source,
    });
    Ok(inertia::render(
        "Admin/Missing",
        props! {
            videos,
            sort,
            source => filters.source,
            params,
        },
    )
    .into_response())
}

/// Queue a download for one missing video (the missing page's per-row
/// trigger). A video that already has a file is a no-op, not a duplicate
/// job — a re-click after a download finished should not re-download.
pub async fn download_missing_video(video: Video) -> laravel::Result<Redirect> {
    if VideoFile::query()
        .filter(VideoFile::video_id.eq(video.uuid))
        .first()
        .await?
        .is_some()
    {
        return Ok(Redirect::back().with("status", "That video already has a local file."));
    }
    DownloadVideo::queue(video, None).await?;
    Ok(Redirect::back().with("status", "Download queued."))
}

/// Queue downloads for every missing video, with the same disk-space
/// guard as `download:missing --queue`.
pub async fn download_all_missing(config: Section<MyTube>) -> laravel::Result<Redirect> {
    let videos = Video::query().doesnt_have(Video::files).get().await?;
    if videos.is_empty() {
        return Ok(Redirect::back().with("status", "No videos are missing local files."));
    }
    let dir = PathBuf::from(&config.download_dir);
    let total: u64 = videos.iter().map(estimate_bytes).sum();
    tokio::fs::create_dir_all(&dir).await?;
    if let Err(e) = ensure_disk_space(&dir, total) {
        return Ok(Redirect::back().with("status", format!("Refusing to queue {} downloads: {e}", videos.len())));
    }
    for video in &videos {
        DownloadVideo::queue(video.clone(), Some(dir.clone())).await?;
    }
    Ok(Redirect::back().with("status", format!("Queued {} downloads.", videos.len())))
}

// ---------------------------------------------------------------------------
// Queue
// ---------------------------------------------------------------------------

/// PHP `QueueController::index`, on the ideal schema: the `ImportRun`
/// list (newest first) plus the `ImportError` list with retry buttons.
/// `stale_run_ids` flags the `Pending` runs whose job is gone, so the
/// page can surface them for pruning.
pub async fn queue() -> laravel::Result<Page> {
    let runs = ImportRun::query()
        .latest(ImportRun::created_at)
        .paginate(25)
        .await?
        .with_query_string();
    let errors = ImportError::query()
        .latest(ImportError::created_at)
        .paginate(25)
        .await?
        .with_query_string();
    let mut stale_run_ids = Vec::new();
    for run in runs.items() {
        if is_stale(run).await? {
            stale_run_ids.push(run.id);
        }
    }

    Ok(inertia::render("Admin/Queue", props! { runs, errors, stale_run_ids }))
}

/// A `Pending` run whose job is gone, so it will never move on its own:
///
/// - a download whose video no longer exists: the worker discards jobs
///   whose model row is gone, leaving the run orphaned (the Phase 3
///   leftover this page prunes);
/// - anything still `Pending` past the longest job timeout (1h): it was
///   never picked up.
///
/// Pruning deletes the run row only, never a queued job — a job that
/// still exists runs when its worker restarts, just without its run.
async fn is_stale(run: &ImportRun) -> laravel::Result<bool> {
    if run.status != ImportRunStatus::Pending {
        return Ok(false);
    }
    if run.kind == ImportRunKind::Download
        && let Some(source_type) = run.source_type
        && let Some(id) = download_video_id(source_type, &run.subject)
    {
        let exists = Video::query()
            .filter(Video::source_type.eq(source_type) & Video::external_id.eq(&id))
            .first()
            .await?
            .is_some();
        if !exists {
            return Ok(true);
        }
    }
    Ok(run.created_at < (laravel::now() - 1.hours()).into())
}

/// The canonical video id for a download run's subject URL, per its
/// source — the id the video row was imported under. `None` when the
/// subject is not a video URL for that source.
fn download_video_id(source_type: SourceType, subject: &str) -> Option<String> {
    match source_type {
        SourceType::Youtube => matches!(detect_youtube_url(subject), Some(DetectedUrl::Video(_)))
            .then(|| youtube_video_id(subject))
            .flatten(),
        SourceType::Twitch => matches!(detect_twitch_url(subject), Some(DetectedUrl::Video(_)))
            .then(|| twitch_video_id(subject))
            .flatten(),
        _ => None,
    }
}

/// Delete every stale `Pending` run.
pub async fn prune_stale_runs() -> laravel::Result<Redirect> {
    let pending = ImportRun::query()
        .filter(ImportRun::status.eq(ImportRunStatus::Pending))
        .get()
        .await?;
    let mut pruned = 0;
    for run in pending {
        if is_stale(&run).await? {
            ImportRun::query().filter(ImportRun::id.eq(run.id)).delete().await?;
            pruned += 1;
        }
    }
    Ok(Redirect::back().with("status", format!("Pruned {pruned} stale runs.")))
}

/// Retry one run: a download re-dispatches its job for the same video,
/// a playlist/channel re-dispatches its import job, a single URL or a
/// filesystem directory re-imports inline (the same shape as the
/// original invocation). The retry creates a fresh run; the old run
/// stays as history.
pub async fn retry_run(import_run: ImportRun, config: Section<MyTube>) -> laravel::Result<Redirect> {
    let registry = import::registry(&config);
    let message = match import_run.kind {
        ImportRunKind::Download => {
            let Some(video) = download_run_video(&import_run).await? else {
                return Err(laravel::abort(404));
            };
            DownloadVideo::queue(video, None).await?;
            "Retry started.".to_string()
        }
        ImportRunKind::Url => retry_url(&registry, &import_run).await?,
        ImportRunKind::Playlist => {
            ProcessPlaylistImport::queue(import_run.subject.clone(), import_run.source_type).await?;
            "Retry started.".to_string()
        }
        ImportRunKind::Channel => {
            // The original form's flags are not stored on the run; retry
            // with videos, without playlists — the common case.
            ProcessChannelImport::queue(import_run.subject.clone(), import_run.source_type, true, false).await?;
            "Retry started.".to_string()
        }
        ImportRunKind::Filesystem => {
            let mut new_run =
                engine::start_run(ImportRunKind::Filesystem, import_run.source_type, &import_run.subject).await?;
            let outcome = engine::import_filesystem(
                Path::new(&import_run.subject),
                &engine::FilesystemOptions {
                    retry: true,
                    ..Default::default()
                },
                &config,
            )
            .await?;
            engine::finish_run(&mut new_run, &outcome).await?;
            "Retry started.".to_string()
        }
    };
    Ok(Redirect::back().with("status", message))
}

/// The video a download run belongs to, resolved from its subject URL.
/// `None` when the subject is not a video URL for the run's source or
/// the video is gone — either way there is nothing to re-download.
async fn download_run_video(run: &ImportRun) -> laravel::Result<Option<Video>> {
    let Some(source_type) = run.source_type else {
        return Ok(None);
    };
    let Some(id) = download_video_id(source_type, &run.subject) else {
        return Ok(None);
    };
    Video::query()
        .filter(Video::source_type.eq(source_type) & Video::external_id.eq(&id))
        .first()
        .await
}

/// Retry one recorded error: re-import its subject (a URL of any kind,
/// or the parent directory of a filesystem path) with a fresh run, and
/// drop the error row on success.
pub async fn retry_error(import_error: ImportError, config: Section<MyTube>) -> laravel::Result<Redirect> {
    let registry = import::registry(&config);
    if let Some((source, detected)) = registry.detect(&import_error.subject) {
        let kind = match detected {
            DetectedUrl::Video(_) => ImportRunKind::Url,
            DetectedUrl::Playlist(_) => ImportRunKind::Playlist,
            DetectedUrl::Channel(_) => ImportRunKind::Channel,
        };
        let mut run = engine::start_run(kind, Some(source.source_type()), &import_error.subject).await?;
        match engine::import_url(&registry, &import_error.subject, true).await {
            Ok(outcome) => {
                engine::finish_run(&mut run, &outcome).await?;
            }
            Err(e) => {
                fail_run(
                    &mut run,
                    Some(source.source_type()),
                    &import_error.subject,
                    &e.to_string(),
                )
                .await?;
                return Ok(Redirect::back().with("status", format!("Retry failed: {e}")));
            }
        }
    } else {
        let path = Path::new(&import_error.subject);
        let Some(dir) = path.parent() else {
            return Ok(Redirect::back().with("status", "Cannot retry: the recorded path has no parent directory."));
        };
        if !dir.is_dir() {
            return Ok(Redirect::back().with("status", "Cannot retry: the recorded directory no longer exists."));
        }
        let mut run = engine::start_run(
            ImportRunKind::Filesystem,
            Some(import_error.source_type),
            &dir.to_string_lossy(),
        )
        .await?;
        let outcome = engine::import_filesystem(
            dir,
            &engine::FilesystemOptions {
                retry: true,
                ..Default::default()
            },
            &config,
        )
        .await?;
        engine::finish_run(&mut run, &outcome).await?;
        if outcome.errors > 0 {
            return Ok(Redirect::back().with("status", "Retry finished with errors — see the queue."));
        }
    }
    ImportError::query()
        .filter(ImportError::uuid.eq(import_error.uuid))
        .delete()
        .await?;
    Ok(Redirect::back().with("status", "Retry succeeded."))
}

/// Re-import one URL with a fresh run (the retry path for `Url` runs).
/// Returns the flash message for the redirect: `Ok` means the retry
/// itself ran, and the message says whether it succeeded.
async fn retry_url(registry: &import::source::SourceRegistry, run: &ImportRun) -> laravel::Result<String> {
    let mut new_run = engine::start_run(ImportRunKind::Url, run.source_type, &run.subject).await?;
    match engine::import_url(registry, &run.subject, true).await {
        Ok(outcome) => {
            engine::finish_run(&mut new_run, &outcome).await?;
            Ok("Retry started.".to_string())
        }
        Err(e) => {
            fail_run(&mut new_run, run.source_type, &run.subject, &e.to_string()).await?;
            Ok(format!("Retry failed: {e}"))
        }
    }
}
