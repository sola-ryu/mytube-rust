//! Maintenance commands (Phase 4): ports of PHP's `import:delete-missing`,
//! `import:delete-duplicates`, `import:metadata`, `import:thumbnails`, plus
//! the generalized playlist refresh `import:refresh-playlists` — which
//! replaces PHP's YouTube-only `youtube:update-playlists` (its TODO asked
//! for exactly this generalization) by refreshing every playlist through
//! the source registry, whatever its source is.

use std::path::Path;

use laravel::config::Section;
use laravel::console::{Choice, Console, command};
use laravel::model::update;

use crate::config::mytube::MyTube;
use crate::import::engine::ImportOutcome;
use crate::import::{self, engine, ffprobe, filesystem, metadata};
use crate::models::{ImportRunKind, Playlist, Video, VideoFile, video_file_url};

/// Delete a video file's row (and the file itself, when it is still
/// there) — PHP's `VideoFile::delete()`, which unlinks first.
async fn delete_video_file(file: &VideoFile) -> laravel::Result<()> {
    let _ = std::fs::remove_file(&file.path);
    file.clone().delete().await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// import:delete-missing
// ---------------------------------------------------------------------------

/// Delete file records for files no longer on disk.
#[command("import:delete-missing")]
pub async fn delete_missing(console: &mut Console) -> laravel::Result<u8> {
    let files = VideoFile::query().get().await?;
    let mut deleted = 0;
    for file in files {
        if !Path::new(&file.path).is_file() {
            delete_video_file(&file).await?;
            deleted += 1;
        }
    }
    console.line(format!("{deleted} records deleted."));
    Ok(0)
}

// ---------------------------------------------------------------------------
// import:delete-duplicates
// ---------------------------------------------------------------------------

/// Delete duplicate video files interactively.
#[command("import:delete-duplicates")]
pub async fn delete_duplicates(
    /// Keep the specified mime-type.
    #[arg(short, long)]
    mime_type: Option<String>,
    /// Keep the specified resolution (height).
    #[arg(long)]
    resolution: Option<i64>,
    /// Delete files without confirmation.
    #[arg(short, long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let videos = Video::query().with(Video::files).get().await?;
    let duplicates: Vec<&Video> = videos.iter().filter(|v| v.files.len() > 1).collect();
    console.line(format!("Found {} videos with duplicate files.", duplicates.len()));

    for video in duplicates {
        let files = &video.files;
        // The choice default is the files matching --mime-type /
        // --resolution, as in PHP; with no options the default keeps
        // everything, so a non-interactive run deletes nothing.
        let default_keep: Vec<i64> = if mime_type.is_none() && resolution.is_none() {
            files.iter().map(|file| file.id).collect()
        } else {
            files
                .iter()
                .filter(|file| {
                    mime_type.as_deref().is_none_or(|mime| file.mime_type == mime)
                        && resolution.is_none_or(|height| file.height == Some(height))
                })
                .map(|file| file.id)
                .collect()
        };
        let choices: Vec<Choice<i64>> = files
            .iter()
            .map(|file| Choice::new(file.id, file_label(file)))
            .collect();
        let keep = console
            .multiselect(format!("Files to keep for: [{}] {}", video.uuid, video.title), choices)
            .default(default_keep)
            .await?;

        for file in files {
            if keep.contains(&file.id) {
                continue;
            }
            if !force && !console.confirm(format!("Delete: {}", file.path)).default(false).await? {
                continue;
            }
            console.line(format!("Deleting: {}", file.path));
            delete_video_file(file).await?;
        }
    }
    Ok(0)
}

/// PHP's choice label: `MP4 12.3 MiB - dirname/basename`.
fn file_label(file: &VideoFile) -> String {
    let path = Path::new(&file.path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    let size_mib = file.size.unwrap_or(0) as f64 / 1024.0 / 1024.0;
    let dir = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    let name = match (dir, path.file_name()) {
        (Some(dir), Some(base)) => format!("{dir}/{}", base.to_string_lossy()),
        _ => path.to_string_lossy().into_owned(),
    };
    format!("{ext} {size_mib:.1} MiB - {name} {}", file.id)
}

// ---------------------------------------------------------------------------
// import:metadata
// ---------------------------------------------------------------------------

/// Import missing metadata for video files.
#[command("import:metadata")]
pub async fn import_metadata(
    /// Skip metadata that requires ffprobe. Long form only: the `-n`
    /// short is the console's reserved `--no-interaction`.
    #[arg(long)]
    no_ffprobe: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    // PHP only looked at files missing `size` (and, with ffprobe, missing
    // `width` too) — which meant a file with a size but no dimensions was
    // never probed. The intent is "missing metadata", so either gap
    // qualifies here.
    let files = VideoFile::query().get().await?;
    let missing: Vec<&VideoFile> = files
        .iter()
        .filter(|file| file.size.is_none() || (!no_ffprobe && file.width.is_none()))
        .collect();
    if missing.is_empty() {
        console.line("No video files are missing metadata.");
        return Ok(0);
    }

    let mut updated = 0;
    for file in missing {
        let path = Path::new(&file.path);
        if !path.is_file() {
            console.warn(format!("File does not exist: {}", file.path));
            continue;
        }
        let mut size = file.size;
        let mut width = file.width;
        let mut height = file.height;
        let mut duration = file.duration;
        if size.is_none() {
            size = std::fs::metadata(path).ok().map(|m| m.len() as i64);
        }
        if width.is_none()
            && !no_ffprobe
            && let Some(probe) = ffprobe::probe(path).await
        {
            width = width.or(probe.width);
            height = height.or(probe.height);
            duration = duration.or(probe.duration);
        }
        if size != file.size || width != file.width || height != file.height || duration != file.duration {
            let mut file = file.clone();
            update!(file {
                size,
                width,
                height,
                duration,
            })
            .await?;
            updated += 1;
        }
    }
    console.line(format!("Updated metadata for {updated} files."));
    Ok(0)
}

// ---------------------------------------------------------------------------
// import:thumbnails
// ---------------------------------------------------------------------------

/// Import thumbnail images from filesystem when missing from the
/// database. Sidecar thumbnails mapped through the prefix configuration
/// win, else the JSON thumbnail URL — the same order the import engine
/// uses. No ffmpeg generation in this phase (deferred, not cut).
#[command("import:thumbnails")]
pub async fn import_thumbnails(console: &mut Console, config: Section<MyTube>) -> laravel::Result<u8> {
    let videos = Video::query().has(Video::files).with(Video::files).get().await?;
    let missing: Vec<&Video> = videos
        .iter()
        .filter(|video| video.thumbnail_url.is_none() || video.poster_url.is_none())
        .collect();
    if missing.is_empty() {
        console.line("No videos missing thumbnails with files available.");
        return Ok(0);
    }

    let mut updated = 0;
    for video in missing {
        for file in &video.files {
            let Some(url) = thumbnail_for_file(file, video, &config) else {
                continue;
            };
            let mut video = video.clone();
            update!(video {
                thumbnail_url: Some(url.clone()),
                poster_url: Some(url),
            })
            .await?;
            updated += 1;
            break;
        }
    }
    console.line(format!("Updated thumbnails for {updated} videos."));
    Ok(0)
}

/// The thumbnail URL for one file: the sidecar image mapped to a public
/// URL, else the thumbnail URL from the sidecar `.info.json`.
fn thumbnail_for_file(file: &VideoFile, video: &Video, config: &MyTube) -> Option<String> {
    let path = Path::new(&file.path);
    if let Some(image) = filesystem::find_sidecar_image(path, &video.external_id)
        && let Some(url) = video_file_url(&image.to_string_lossy(), config)
    {
        return Some(url);
    }
    let info_json = filesystem::find_sidecar_info_json(path, &video.external_id)?;
    let text = std::fs::read_to_string(info_json).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    metadata::thumbnail_from_json(&json)
}

// ---------------------------------------------------------------------------
// import:refresh-playlists
// ---------------------------------------------------------------------------

/// Refresh every playlist from its source (all sources, not just
/// YouTube — the generalization PHP's `youtube:update-playlists` TODO
/// asked for). One run per playlist, so the queue page shows each
/// refresh; failures are recorded as import errors and the command
/// exits 1 when any playlist failed.
#[command("import:refresh-playlists")]
pub async fn refresh_playlists(console: &mut Console, config: Section<MyTube>) -> laravel::Result<u8> {
    let registry = import::registry(&config);
    let playlists = Playlist::query().get().await?;
    let mut refreshed = 0;
    let mut failed = 0;
    for playlist in playlists {
        let Some(url) = playlist.source_link() else {
            console.warn(format!("Skipping playlist {}: no source link.", playlist.uuid));
            continue;
        };
        let mut run = engine::start_run(ImportRunKind::Playlist, Some(playlist.source_type), &url).await?;
        match engine::import_playlist_url(&registry, &url, true).await {
            Ok(outcome) => {
                engine::finish_run(&mut run, &outcome).await?;
                console.line(format!("{url}: refreshed (run #{})", run.id));
                refreshed += 1;
            }
            Err(e) => {
                engine::record_error(playlist.source_type, &url, &e.to_string()).await?;
                engine::finish_run(
                    &mut run,
                    &ImportOutcome {
                        items_imported: 0,
                        errors: 1,
                    },
                )
                .await?;
                console.error(format!("{url}: {e}"));
                failed += 1;
            }
        }
    }
    if failed > 0 {
        console.error(format!("Refreshed {refreshed} playlists, {failed} failed."));
        Ok(1)
    } else {
        console.line(format!("Refreshed {refreshed} playlists."));
        Ok(0)
    }
}
