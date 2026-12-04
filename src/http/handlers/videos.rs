use laravel::config::Section;
use laravel::http::{Query, Request, Response};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::config::mytube::MyTube;
use crate::delete::delete_video;
use crate::http::handlers::support::{
    best_file, file_views, format_description, is_favorite, parse_bool, playlist_cards_plain,
};
use crate::models::{Playlist, PlaylistItem, SourceType, Video, VideoFile, Visibility};

#[laravel::query]
pub struct VideoFilters {
    sort: Option<String>,
    source: Option<String>,
    visibility: Option<String>,
    files: Option<String>,
    resolution: Option<String>,
    mime_type: Option<String>,
}

pub async fn index(Query(filters): Query<VideoFilters>) -> laravel::Result<Response> {
    // PHP validates these three and redirects to the index with a flashed
    // error when they fail; `#[laravel::query]` structs are lenient and
    // would silently fall back, so validate here.
    let mut errors: Vec<String> = Vec::new();
    let sort = filters.sort.clone().unwrap_or_else(|| "published_at".into());
    if !matches!(sort.as_str(), "published_at" | "created_at") {
        errors.push("The selected sort is invalid.".into());
    }
    if let Some(visibility) = &filters.visibility
        && !matches!(visibility.as_str(), "public" | "unlisted" | "private")
    {
        errors.push("The selected visibility is invalid.".into());
    }
    let files = match &filters.files {
        Some(value) => match parse_bool(value) {
            Some(parsed) => Some(parsed),
            None => {
                errors.push("The files field must be true or false.".into());
                None
            }
        },
        None => None,
    };
    if !errors.is_empty() {
        return Ok(redirect!(self::index).with("status", errors.join("\n")).into_response());
    }

    let mut query = Video::query()
        .with(Video::channel)
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height);
    if let Some(source) = &filters.source {
        // An unknown source matches nothing, as in PHP.
        match SourceType::from_name(source) {
            Some(source_type) => query = query.filter(Video::source_type.eq(source_type)),
            None => query = query.filter(Video::uuid.eq(Uuid::nil())),
        }
    }
    if let Some(visibility) = &filters.visibility {
        // Already validated above, so this is exhaustive.
        let visibility = match visibility.as_str() {
            "public" => Visibility::Public,
            "unlisted" => Visibility::Unlisted,
            _ => Visibility::Private,
        };
        query = query.filter(Video::visibility.eq(visibility));
    }
    if let Some(resolution) = &filters.resolution {
        if resolution == "portrait" {
            // The PHP quirk, kept because the ideal schema makes it free:
            // `portrait` matches videos whose files are taller than wide.
            query = query.has_where(Video::files, VideoFile::height.lt(VideoFile::width));
        } else if let Ok(height) = resolution.parse::<i64>() {
            query = query.has_where(Video::files, VideoFile::height.eq(height));
        } else {
            // A non-numeric resolution matches nothing in PHP either.
            query = query.has_where(Video::files, VideoFile::height.eq(i64::MIN));
        }
    }
    // PHP reads `mime_type` without validating it.
    if let Some(mime_type) = &filters.mime_type {
        query = query.has_where(Video::files, VideoFile::mime_type.eq(mime_type.as_str()));
    }
    if files.is_some() && filters.resolution.is_none() && filters.mime_type.is_none() {
        if files == Some(true) {
            query = query.has(Video::files);
        } else {
            query = query.doesnt_have(Video::files);
        }
    }
    let query = match sort.as_str() {
        "created_at" => query.latest(Video::created_at),
        _ => query.latest(Video::published_at),
    };
    let videos = query.latest(Video::uuid).paginate(24).await?.with_query_string();

    let params = serde_json::json!({
        "sort": filters.sort,
        "source": filters.source,
        "visibility": filters.visibility,
        "files": filters.files,
        "resolution": filters.resolution,
        "mime_type": filters.mime_type,
    });
    Ok(inertia::render(
        "Videos/Index",
        props! {
            videos,
            sort,
            source => filters.source,
            params,
        },
    )
    .into_response())
}

#[laravel::query]
pub struct ShowQuery {
    playlist: Option<String>,
}

pub async fn show(
    video: Video,
    Query(query): Query<ShowQuery>,
    config: Section<MyTube>,
    request: Request,
) -> laravel::Result<Response> {
    let mut playlist: Option<Playlist> = None;
    if let Some(playlist_uuid) = &query.playlist
        && let Ok(playlist_uuid) = Uuid::parse_str(playlist_uuid)
    {
        playlist = Playlist::query()
            .filter(Playlist::uuid.eq(playlist_uuid))
            .has_where(Playlist::items, PlaylistItem::video_id.eq(video.uuid))
            .with(
                Playlist::items
                    .query(|items| items.order_by(PlaylistItem::position))
                    .with(PlaylistItem::video.with(Video::channel)),
            )
            .first()
            .await?;
    }

    let mut video = video;
    video.load((Video::channel, Video::files)).await?;
    let mut playlists = Vec::new();
    if playlist.is_none() {
        // PHP loads the video's playlists with firstItem+video and an
        // items count (no duration) when no ?playlist is given.
        let related = video
            .playlists()
            .query()
            .with(Playlist::first_item.with(PlaylistItem::video))
            .with_count(Playlist::items)
            .get()
            .await?;
        playlists = playlist_cards_plain(related);
    }

    let files = file_views(&video.files, &config);
    let is_favorite = is_favorite(&request, "video", video.uuid).await?;
    // No local file: the page shows the remote embed, explicitly labelled
    // as an external player — never a silent fallback.
    let embed_url = if video.files.is_empty() {
        video.embed_url(&request.host())
    } else {
        None
    };
    // The player source: the proxy endpoint by default, or the direct
    // prefix-mapped URL when VIDEO_FILE_PLAYBACK=direct.
    let stream_url = best_file(&video.files).and_then(|file| {
        if config.playback_is_direct() {
            file.url(&config)
        } else {
            Some(format!("/stream/{}", video.uuid))
        }
    });

    let description_html = format_description(&video.description);
    let source_link = video
        .channel
        .try_loaded()
        .and_then(|channel| channel.as_ref())
        .and_then(|channel| video.source_link(channel));
    Ok(inertia::render(
        "Videos/Show",
        props! {
            video,
            files,
            playlist,
            playlists,
            is_favorite,
            embed_url,
            stream_url,
            source_link,
            description_html,
        },
    )
    .into_response())
}

/// PHP `VideoController::destroy` (admin-only, see routes): delete the
/// video, unlinking its local files when `?files=1`. The flags ride in
/// the query string — Inertia sends `router.delete` data in the body,
/// which a DELETE route cannot rely on. An invalid flag redirects back
/// with a flashed error, as the index does for invalid filters.
#[laravel::query]
pub struct DestroyVideo {
    files: Option<String>,
}

pub async fn destroy(
    video: Video,
    Query(flags): Query<DestroyVideo>,
    config: Section<MyTube>,
) -> laravel::Result<Response> {
    let files = match parse_destroy_flag("files", &flags.files) {
        Ok(files) => files,
        Err(message) => return Ok(Redirect::back().with("status", message).into_response()),
    };
    delete_video(&video, files, &config).await?;
    Ok(redirect!(self::index).with("status", "Video deleted.").into_response())
}

/// A destroy flag from the query string: absent is false, `1`/`true`/
/// `on`/`yes` is true — anything else is a validation error, as in PHP.
pub fn parse_destroy_flag(field: &str, value: &Option<String>) -> Result<bool, String> {
    match value.as_deref() {
        None => Ok(false),
        Some(value) => parse_bool(value).ok_or_else(|| format!("The {field} field must be true or false.")),
    }
}
