//! The import engine: the only path from source JSON to the database.
//!
//! Every import creates an [`ImportRun`]; per-item failures are recorded
//! as [`ImportError`] rows and the run finishes `Failed` with a summary,
//! but the items that did import stay imported — a partial import is never
//! rolled back (a channel import hitting YouTube's bot-gate partway keeps
//! what it got, per the Phase 0 spike B finding).
//!
//! Identity rule, applied everywhere here: a video/channel/playlist is
//! identified by `(source_type, external_id)` plus its internal `uuid`.
//! A bare external id is never a key.

use std::path::Path;

use laravel::model::{create, update};
use serde_json::Value;

use crate::config::mytube::MyTube;
use crate::import::filesystem::{self, ScannedFile};
use crate::import::metadata::{self, ChannelMeta, PlaylistMeta, VideoMeta};
use crate::import::source::{SourceError, SourceRegistry};
use crate::models::{
    Channel, DetectedUrl, ImportError, ImportRun, ImportRunKind, ImportRunStatus, Playlist, PlaylistItem, SourceType,
    Video, VideoFile, video_file_url,
};

/// What one import run produced.
#[derive(Debug, Default)]
pub struct ImportOutcome {
    pub items_imported: i64,
    pub errors: i64,
}

/// Options for a filesystem import.
#[derive(Debug, Default, Clone)]
pub struct FilesystemOptions {
    pub source: Option<SourceType>,
    pub exclude: Vec<String>,
    pub retry: bool,
}

// ---------------------------------------------------------------------------
// Import runs
// ---------------------------------------------------------------------------

/// Create a run in `Running` state. The caller finishes it with [`finish_run`].
pub async fn start_run(
    kind: ImportRunKind,
    source_type: Option<SourceType>,
    subject: &str,
) -> laravel::Result<ImportRun> {
    let run = create!(ImportRun {
        kind,
        source_type,
        subject: subject.to_string(),
        status: ImportRunStatus::Running,
        ..
    })
    .await?;
    Ok(run)
}

/// Create a run in `Pending` state for a queued job: the run is visible
/// on the admin queue page from dispatch, and the job flips it to
/// `Running` with [`mark_running`] when it starts.
pub async fn create_pending_run(
    kind: ImportRunKind,
    source_type: Option<SourceType>,
    subject: &str,
) -> laravel::Result<ImportRun> {
    let run = create!(ImportRun {
        kind,
        source_type,
        subject: subject.to_string(),
        status: ImportRunStatus::Pending,
        ..
    })
    .await?;
    Ok(run)
}

/// Flip a `Pending` run to `Running` when its queued job starts.
pub async fn mark_running(run: &mut ImportRun) -> laravel::Result<()> {
    update!(run {
        status: ImportRunStatus::Running,
    })
    .await?;
    Ok(())
}

/// Finish a run: `Done` when nothing failed, `Failed` with a summary when
/// anything did. Mutates the run in place.
pub async fn finish_run(run: &mut ImportRun, outcome: &ImportOutcome) -> laravel::Result<()> {
    let (status, error) = if outcome.errors > 0 {
        (
            ImportRunStatus::Failed,
            Some(format!(
                "{} of {} items failed",
                outcome.errors,
                outcome.items_imported + outcome.errors
            )),
        )
    } else {
        (ImportRunStatus::Done, None)
    };
    update!(run {
        status,
        items_imported: outcome.items_imported,
        error,
        finished_at: laravel::now(),
    })
    .await?;
    Ok(())
}

/// Record one item failure, upserted by `(source_type, subject)` so a
/// retry replaces the old failure instead of duplicating it.
pub async fn record_error(source_type: SourceType, subject: &str, reason: &str) -> laravel::Result<ImportError> {
    let error = ImportError::update_or_create(
        ImportError::source_type.eq(source_type) & ImportError::subject.eq(subject),
        create!(ImportError {
            source_type,
            subject: subject.to_string(),
            reason: reason.to_string(),
            ..
        }),
    )
    .await?;
    Ok(error)
}

/// Clear the recorded failure for a subject (a successful re-import).
pub async fn clear_error(source_type: SourceType, subject: &str) -> laravel::Result<()> {
    ImportError::query()
        .filter(ImportError::source_type.eq(source_type) & ImportError::subject.eq(subject))
        .delete()
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Upserts: JSON -> models
// ---------------------------------------------------------------------------

/// Upsert a channel from yt-dlp JSON. Returns the channel.
pub async fn import_channel_json(source_type: SourceType, json: &Value) -> laravel::Result<Channel> {
    let meta: ChannelMeta =
        metadata::parse_channel(json).map_err(|e| laravel::Error::msg(format!("invalid channel JSON: {e}")))?;
    let channel = Channel::update_or_create(
        Channel::source_type.eq(source_type) & Channel::external_id.eq(&meta.external_id),
        create!(Channel {
            source_type,
            external_id: meta.external_id,
            title: meta.title,
            description: meta.description,
            custom_url: meta.custom_url,
            country: meta.country,
            thumbnail_url: meta.thumbnail_url,
            published_at: meta.published_at,
            metadata: Some(meta.raw),
            ..
        }),
    )
    .await?;
    Ok(channel)
}

/// Upsert a video from yt-dlp JSON, upserting its channel first when the
/// JSON names one. Returns the video.
pub async fn import_video_json(source_type: SourceType, json: &Value) -> laravel::Result<Video> {
    let meta: VideoMeta =
        metadata::parse_video(json).map_err(|e| laravel::Error::msg(format!("invalid video JSON: {e}")))?;

    let (channel_id, channel_title) = twitch_channel_from_json(source_type, &meta, json);
    let channel = match &channel_id {
        Some(channel_id) => {
            let channel_json = channel_json_from_video(json, channel_id, &channel_title);
            Some(import_channel_json(source_type, &channel_json).await?)
        }
        None => None,
    };

    let video = match channel {
        Some(channel) => {
            Video::update_or_create(
                Video::source_type.eq(source_type) & Video::external_id.eq(&meta.external_id),
                create!(Video {
                    source_type,
                    external_id: meta.external_id,
                    channel: &channel,
                    title: meta.title,
                    description: meta.description,
                    visibility: meta.visibility,
                    is_livestream: meta.is_livestream,
                    duration: meta.duration,
                    thumbnail_url: meta.thumbnail_url,
                    published_at: meta.published_at,
                    metadata: Some(meta.raw),
                    ..
                }),
            )
            .await?
        }
        None => {
            Video::update_or_create(
                Video::source_type.eq(source_type) & Video::external_id.eq(&meta.external_id),
                create!(Video {
                    source_type,
                    external_id: meta.external_id,
                    title: meta.title,
                    description: meta.description,
                    visibility: meta.visibility,
                    is_livestream: meta.is_livestream,
                    duration: meta.duration,
                    thumbnail_url: meta.thumbnail_url,
                    published_at: meta.published_at,
                    metadata: Some(meta.raw),
                    ..
                }),
            )
            .await?
        }
    };
    Ok(video)
}

/// The channel a video JSON names, as (external id, title).
///
/// Normally this is the parsed `channel_id` / `channel_title`. Twitch VOD
/// JSON has no `channel_id` — the channel is the uploader login, as PHP's
/// yt-dlp path derived it (`uploader_id ?? channel_id ?? display_id`).
/// A full VOD JSON carries the login as `uploader_id`; a flat entry from
/// a channel's videos listing carries it as `playlist_id`, guarded by the
/// listing title so a collection's entries never mis-key a channel
/// (a collection title never ends with the videos-listing suffix).
/// Other sources keep the parsed values unchanged.
fn twitch_channel_from_json(
    source_type: SourceType,
    meta: &metadata::VideoMeta,
    json: &Value,
) -> (Option<String>, Option<String>) {
    if let Some(channel_id) = &meta.channel_external_id {
        return (Some(channel_id.clone()), meta.channel_title.clone());
    }
    if source_type != SourceType::Twitch {
        return (None, None);
    }
    let login = json
        .get("uploader_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let title = json.get("playlist_title").and_then(Value::as_str).unwrap_or("");
            if title.ends_with(metadata::TWITCH_VIDEOS_LISTING_SUFFIX) {
                json.get("playlist_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            } else {
                None
            }
        });
    match login {
        // The login is the channel's title too: a flat entry names no
        // channel title of its own.
        Some(login) => (Some(login.clone()), Some(login)),
        None => (None, None),
    }
}

/// A channel JSON object synthesized from a video's JSON, for the
/// video → channel upsert. The video JSON carries `channel_id`, `channel`,
/// `uploader`, `uploader_id`, `channel_url`, and `description`, which is
/// what [`metadata::parse_channel`] reads.
fn channel_json_from_video(json: &Value, channel_id: &str, channel_title: &Option<String>) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("id".into(), Value::String(channel_id.to_string()));
    if let Some(title) = channel_title {
        obj.insert("channel".into(), Value::String(title.clone()));
    }
    for key in ["uploader", "uploader_id", "channel_url", "description", "country"] {
        if let Some(value) = json.get(key) {
            obj.insert(key.into(), value.clone());
        }
    }
    // A channel's published_at is not derivable from a video; leave it out.
    Value::Object(obj)
}

/// Upsert a playlist from yt-dlp JSON, upserting its channel first when
/// the JSON names one. Items are synced separately by [`sync_playlist_items`].
pub async fn import_playlist_json(source_type: SourceType, json: &Value) -> laravel::Result<Playlist> {
    let meta: PlaylistMeta =
        metadata::parse_playlist(json).map_err(|e| laravel::Error::msg(format!("invalid playlist JSON: {e}")))?;

    let channel = match &meta.channel_external_id {
        Some(channel_id) => {
            let mut obj = serde_json::Map::new();
            obj.insert("id".into(), Value::String(channel_id.clone()));
            if let Some(title) = &meta.channel_title {
                obj.insert("channel".into(), Value::String(title.clone()));
            }
            Some(import_channel_json(source_type, &Value::Object(obj)).await?)
        }
        None => None,
    };

    let playlist = match channel {
        Some(channel) => {
            Playlist::update_or_create(
                Playlist::source_type.eq(source_type) & Playlist::external_id.eq(&meta.external_id),
                create!(Playlist {
                    source_type,
                    external_id: meta.external_id,
                    channel: &channel,
                    title: meta.title,
                    description: meta.description,
                    metadata: Some(meta.raw),
                    ..
                }),
            )
            .await?
        }
        None => {
            Playlist::update_or_create(
                Playlist::source_type.eq(source_type) & Playlist::external_id.eq(&meta.external_id),
                create!(Playlist {
                    source_type,
                    external_id: meta.external_id,
                    title: meta.title,
                    description: meta.description,
                    metadata: Some(meta.raw),
                    ..
                }),
            )
            .await?
        }
    };
    Ok(playlist)
}

/// Sync a playlist's items to the given entry JSONs, in order.
///
/// Items are matched by position, so a re-import keeps each item's `uuid`
/// when the playlist order is unchanged; items past the end of the new
/// list are deleted. Returns the number of items synced. A failing entry
/// is recorded as an [`ImportError`] and skipped, not fatal.
pub async fn sync_playlist_items(
    source_type: SourceType,
    playlist: &Playlist,
    entries: &[Value],
) -> laravel::Result<ImportOutcome> {
    let mut outcome = ImportOutcome::default();
    for (position, entry) in entries.iter().enumerate() {
        let position = position as i64;
        match import_video_json(source_type, entry).await {
            Ok(video) => {
                let existing = PlaylistItem::query()
                    .filter(PlaylistItem::playlist_id.eq(playlist.uuid) & PlaylistItem::position.eq(position))
                    .first()
                    .await?;
                match existing {
                    Some(mut item) => {
                        update!(item { video_id: video.uuid }).await?;
                    }
                    None => {
                        create!(PlaylistItem {
                            playlist,
                            video: &video,
                            position,
                            ..
                        })
                        .await?;
                    }
                }
                outcome.items_imported += 1;
            }
            Err(e) => {
                let subject = entry
                    .get("id")
                    .and_then(Value::as_str)
                    .map(|id| format!("playlist entry {id}"))
                    .unwrap_or_else(|| format!("playlist entry at position {position}"));
                record_error(source_type, &subject, &e.to_string()).await?;
                outcome.errors += 1;
            }
        }
    }
    // Drop items past the end of the new list.
    PlaylistItem::query()
        .filter(PlaylistItem::playlist_id.eq(playlist.uuid) & PlaylistItem::position.gt(entries.len() as i64 - 1))
        .delete()
        .await?;
    Ok(outcome)
}

/// Link a local video file to a video, upserted by path. Metadata comes
/// from the sidecar JSON when present, else from the filesystem (size) and
/// ffprobe (dimensions/duration, best-effort). Returns the file and the
/// (possibly thumbnail-updated) video.
pub async fn import_video_file(
    mut video: Video,
    scanned: &ScannedFile,
    config: &MyTube,
) -> laravel::Result<(VideoFile, Video)> {
    let sidecar: Option<Value> = match &scanned.info_json {
        Some(path) => std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok()),
        None => None,
    };

    let (width, height, duration) = match &sidecar {
        Some(json) => {
            let meta = metadata::parse_video(json).ok();
            (
                meta.as_ref().and_then(|m| m.width),
                meta.as_ref().and_then(|m| m.height),
                meta.as_ref().and_then(|m| m.duration),
            )
        }
        None => (None, None, None),
    };
    let (width, height, duration) = match (width, height, duration) {
        (Some(w), Some(h), Some(d)) => (Some(w), Some(h), Some(d)),
        _ => match crate::import::ffprobe::probe(&scanned.path).await {
            Some(probe) => (
                width.or(probe.width),
                height.or(probe.height),
                duration.or(probe.duration),
            ),
            None => (width, height, duration),
        },
    };

    let size = std::fs::metadata(&scanned.path).ok().map(|m| m.len() as i64);
    let mime_type = mime_type_for(&scanned.path);

    // Thumbnail: the local sidecar image mapped to a public URL wins; else
    // the JSON thumbnail URL (or nothing when there is no sidecar).
    let mut thumbnail_url = scanned
        .thumbnail
        .as_ref()
        .and_then(|image_path| video_file_url(&image_path.to_string_lossy(), config));
    if thumbnail_url.is_none() {
        thumbnail_url = sidecar.as_ref().and_then(metadata::thumbnail_from_json);
    }

    let file = VideoFile::update_or_create(
        VideoFile::path.eq(scanned.path.to_string_lossy().into_owned()),
        create!(VideoFile {
            video: &video,
            path: scanned.path.to_string_lossy().into_owned(),
            mime_type,
            size,
            width,
            height,
            duration,
            ..
        }),
    )
    .await?;

    if let Some(thumbnail_url) = thumbnail_url
        && video.thumbnail_url.as_deref() != Some(thumbnail_url.as_str())
    {
        update!(video {
            thumbnail_url: Some(thumbnail_url.clone()),
            poster_url: Some(thumbnail_url),
        })
        .await?;
    }
    Ok((file, video))
}

/// Mime type for a video file, from its extension.
pub fn mime_type_for(path: &Path) -> String {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mp4") | Some("m4v") => "video/mp4".to_string(),
        Some("mkv") => "video/x-matroska".to_string(),
        Some("webm") => "video/webm".to_string(),
        Some("avi") => "video/x-msvideo".to_string(),
        _ => "application/octet-stream".to_string(),
    }
}

// ---------------------------------------------------------------------------
// URL imports
// ---------------------------------------------------------------------------

/// Import one URL, dispatching on what the registry detects it as.
/// `include_items` controls whether a playlist import syncs its items.
pub async fn import_url(registry: &SourceRegistry, url: &str, include_items: bool) -> laravel::Result<ImportOutcome> {
    let Some((source, detected)) = registry.detect(url) else {
        return Err(SourceError::UnsupportedUrl(url.to_string()).into());
    };
    dispatch(registry, source, detected, include_items).await
}

/// Import one URL with a forced source (the `--source` flag): only that
/// source's detection runs.
pub async fn import_url_from_source(
    registry: &SourceRegistry,
    source_type: SourceType,
    url: &str,
    include_items: bool,
) -> laravel::Result<ImportOutcome> {
    let Some(source) = registry.source(source_type) else {
        return Err(laravel::Error::msg(format!(
            "no source registered for {}",
            source_type.display_name()
        )));
    };
    let Some(detected) = source.detect(url) else {
        return Err(SourceError::UnsupportedUrl(url.to_string()).into());
    };
    dispatch(registry, source, detected, include_items).await
}

async fn dispatch(
    registry: &SourceRegistry,
    source: &dyn crate::import::source::Source,
    detected: DetectedUrl,
    include_items: bool,
) -> laravel::Result<ImportOutcome> {
    match detected {
        DetectedUrl::Video(video_url) => {
            let json = source.fetch_video(&video_url).await?;
            import_video_json(source.source_type(), &json).await?;
            clear_error(source.source_type(), &video_url).await?;
            Ok(ImportOutcome {
                items_imported: 1,
                errors: 0,
            })
        }
        DetectedUrl::Playlist(playlist_url) => import_playlist_url(registry, &playlist_url, include_items).await,
        DetectedUrl::Channel(channel_url) => import_channel_url(registry, &channel_url, true, false).await,
    }
}

/// Import a playlist URL: upsert the playlist, then sync its items unless
/// `--no-items` was given.
pub async fn import_playlist_url(
    registry: &SourceRegistry,
    url: &str,
    include_items: bool,
) -> laravel::Result<ImportOutcome> {
    let Some((source, _)) = registry.detect(url) else {
        return Err(SourceError::UnsupportedUrl(url.to_string()).into());
    };
    let (meta, entries) = source.fetch_playlist(url).await?;
    let playlist = import_playlist_json(source.source_type(), &meta).await?;
    clear_error(source.source_type(), url).await?;
    if !include_items {
        return Ok(ImportOutcome {
            items_imported: 1,
            errors: 0,
        });
    }
    let mut outcome = sync_playlist_items(source.source_type(), &playlist, &entries).await?;
    outcome.items_imported += 1;
    Ok(outcome)
}

/// Import a channel URL: upsert the channel, then enumerate its videos
/// and/or its playlists per the flags.
pub async fn import_channel_url(
    registry: &SourceRegistry,
    url: &str,
    include_videos: bool,
    include_playlists: bool,
) -> laravel::Result<ImportOutcome> {
    let Some((source, _)) = registry.detect(url) else {
        return Err(SourceError::UnsupportedUrl(url.to_string()).into());
    };
    let json = source.fetch_channel(url).await?;
    let channel = import_channel_json(source.source_type(), &json).await?;
    clear_error(source.source_type(), url).await?;

    let mut outcome = ImportOutcome {
        items_imported: 1,
        errors: 0,
    };

    if include_videos {
        // The channel's videos: enumerate the uploads playlist when the
        // channel id is known, else the channel URL itself.
        let enumerate_url = crate::import::ytdlp::uploads_playlist_id(&channel.external_id)
            .map(|uploads| format!("https://www.youtube.com/playlist?list={uploads}"))
            .unwrap_or_else(|| url.to_string());
        match source.enumerate(&enumerate_url).await {
            Ok(entries) => {
                for entry in entries {
                    match import_video_json(source.source_type(), &entry).await {
                        Ok(_) => outcome.items_imported += 1,
                        Err(e) => {
                            let subject = entry
                                .get("id")
                                .and_then(Value::as_str)
                                .map(|id| format!("channel video {id}"))
                                .unwrap_or_else(|| "channel video".to_string());
                            record_error(source.source_type(), &subject, &e.to_string()).await?;
                            outcome.errors += 1;
                        }
                    }
                }
            }
            Err(e) => {
                record_error(source.source_type(), url, &e.to_string()).await?;
                outcome.errors += 1;
            }
        }
    }

    if include_playlists {
        let playlists_url = format!("{}/playlists", url.trim_end_matches('/'));
        match source.enumerate(&playlists_url).await {
            Ok(entries) => {
                for entry in entries {
                    let playlist_url = entry
                        .get("url")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or_else(|| {
                            entry
                                .get("id")
                                .and_then(Value::as_str)
                                .map(|id| format!("https://www.youtube.com/playlist?list={id}"))
                        });
                    match playlist_url {
                        Some(playlist_url) => match import_playlist_url(registry, &playlist_url, true).await {
                            Ok(playlist_outcome) => {
                                outcome.items_imported += playlist_outcome.items_imported;
                                outcome.errors += playlist_outcome.errors;
                            }
                            Err(e) => {
                                record_error(source.source_type(), &playlist_url, &e.to_string()).await?;
                                outcome.errors += 1;
                            }
                        },
                        None => {
                            record_error(source.source_type(), &playlists_url, "playlist entry has no id or url")
                                .await?;
                            outcome.errors += 1;
                        }
                    }
                }
            }
            Err(e) => {
                record_error(source.source_type(), &playlists_url, &e.to_string()).await?;
                outcome.errors += 1;
            }
        }
    }

    Ok(outcome)
}

// ---------------------------------------------------------------------------
// Filesystem imports
// ---------------------------------------------------------------------------

/// Import a directory of yt-dlp output: walk, match `[id]`, parse sidecars,
/// upsert videos + files. Files that already failed are skipped unless
/// `retry` is set; a successful import clears the recorded failure.
pub async fn import_filesystem(
    dir: &Path,
    options: &FilesystemOptions,
    config: &MyTube,
) -> laravel::Result<ImportOutcome> {
    let mut outcome = ImportOutcome::default();
    let scanned = filesystem::scan_directory(dir, &options.exclude, options.source);
    for file in scanned {
        let subject = file.path.to_string_lossy().into_owned();
        if !options.retry {
            let failed = ImportError::query()
                .filter(ImportError::source_type.eq(file.source_type) & ImportError::subject.eq(&subject))
                .first()
                .await?;
            if failed.is_some() {
                continue;
            }
        }
        match import_filesystem_file(file, config).await {
            Ok(_) => {
                clear_error(options.source.unwrap_or(SourceType::Youtube), &subject).await?;
                outcome.items_imported += 1;
            }
            Err(e) => {
                record_error(options.source.unwrap_or(SourceType::Youtube), &subject, &e.to_string()).await?;
                outcome.errors += 1;
            }
        }
    }
    Ok(outcome)
}

/// Import one scanned file: sidecar metadata wins, else a bare video row
/// (title from the id, no channel) plus the file link.
async fn import_filesystem_file(scanned: ScannedFile, config: &MyTube) -> laravel::Result<Video> {
    let sidecar: Option<Value> = match &scanned.info_json {
        Some(path) => {
            let text = std::fs::read_to_string(path)?;
            Some(serde_json::from_str(&text).map_err(|e| SourceError::InvalidJson(e.to_string()))?)
        }
        None => None,
    };

    let video = match sidecar {
        Some(json) => import_video_json(scanned.source_type, &json).await?,
        None => {
            let external_id = scanned.external_id.clone();
            Video::update_or_create(
                Video::source_type.eq(scanned.source_type) & Video::external_id.eq(&external_id),
                create!(Video {
                    source_type: scanned.source_type,
                    external_id,
                    title: scanned.external_id.clone(),
                    description: String::new(),
                    ..
                }),
            )
            .await?
        }
    };

    let (_file, video) = import_video_file(video, &scanned, config).await?;
    Ok(video)
}
