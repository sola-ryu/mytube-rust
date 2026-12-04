//! `generate:thumbs` — minimal ffmpeg thumbnail generation.
//!
//! PHP `GenerateThumbnails`: videos with a local file and a missing
//! `thumbnail_url` or `poster_url`, one frame at 30% of the duration
//! (10s when unknown), a 480x360 thumbnail and a 1280x720 poster under
//! `storage/app/thumbs/generated/`, served at `/thumbs/` by the proxy.
//! The one deliberate difference: no YouTube-only restriction — ffmpeg
//! doesn't care about the source, so Twitch videos with files qualify
//! too. Command only; there is no admin UI trigger.

use std::path::Path;

use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::model::update;
use laravel::str::Uuid;

use crate::config::mytube::MyTube;
use crate::import::thumbs::{self, GENERATED_DIR};
use crate::models::Video;

/// Generate thumbnails and posters with ffmpeg for videos missing one.
/// With no uuids, every video with a local file and a missing
/// `thumbnail_url` or `poster_url` is processed; with uuids, only those.
/// A missing ffmpeg is a clear error and a non-zero exit; a missing
/// ffprobe just falls back to seeking 10s in, as in the import engine.
#[command("generate:thumbs")]
pub async fn generate_thumbs(
    /// Only these video uuids (default: every video missing a thumb/poster).
    uuids: Vec<String>,
    console: &mut Console,
    _config: Section<MyTube>,
) -> laravel::Result<u8> {
    if let Err(e) = thumbs::require_ffmpeg("ffmpeg").await {
        console.error(format!("Cannot generate thumbnails: {e}"));
        return Ok(1);
    }

    let videos = Video::query().has(Video::files).with(Video::files).get().await?;
    let mut missing: Vec<&Video> = videos
        .iter()
        .filter(|video| video.thumbnail_url.is_none() || video.poster_url.is_none())
        .collect();
    if !uuids.is_empty() {
        let wanted: Vec<Uuid> = uuids
            .iter()
            .filter_map(|uuid| match Uuid::parse_str(uuid) {
                Ok(uuid) => Some(uuid),
                Err(_) => {
                    console.error(format!("Ignoring invalid video uuid `{uuid}`."));
                    None
                }
            })
            .collect();
        missing.retain(|video| wanted.contains(&video.uuid));
    }
    if missing.is_empty() {
        console.line("No videos missing thumbnails with files available.");
        return Ok(0);
    }

    let mut generated = 0;
    let mut failed = 0;
    for video in missing {
        let Some(file) = video.files.first() else {
            continue;
        };
        match thumbs::generate(video, file, Path::new(GENERATED_DIR), "ffmpeg", "ffprobe").await {
            Ok(outcome) => {
                let thumbnail_url = if video.thumbnail_url.is_none() && outcome.thumbnail {
                    Some(thumbs::thumb_url(&video.uuid.to_string()))
                } else {
                    video.thumbnail_url.clone()
                };
                let poster_url = if video.poster_url.is_none() && outcome.poster {
                    Some(thumbs::poster_url(&video.uuid.to_string()))
                } else {
                    video.poster_url.clone()
                };
                if thumbnail_url != video.thumbnail_url || poster_url != video.poster_url {
                    let mut video = video.clone();
                    update!(video {
                        thumbnail_url,
                        poster_url,
                    })
                    .await?;
                    generated += 1;
                }
            }
            Err(e) => {
                console.error(format!("{}: {e}", video.uuid));
                failed += 1;
            }
        }
    }
    if failed > 0 {
        console.error(format!("Generated thumbnails for {generated} videos, {failed} failed."));
        return Ok(1);
    }
    console.line(format!("Generated thumbnails for {generated} videos."));
    Ok(0)
}
