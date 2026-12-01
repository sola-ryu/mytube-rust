use laravel::config::Section;
use laravel::http::{Request, Response};
use laravel::prelude::*;
use laravel::view::Html;

use crate::config::mytube::MyTube;
use crate::http::handlers::support::{file_views, format_description, is_favorite, parse_bool, playlist_cards_plain};
use crate::models::{Playlist, PlaylistItem, Video, VideoFile};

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
        return Ok(redirect!(self::index)
            .with("message", errors.join("\n"))
            .with("messageType", "error")
            .into_response());
    }

    let mut query = Video::query()
        .with(Video::channel)
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height);
    if let Some(source) = &filters.source {
        query = query.filter(Video::source_type.eq(source.as_str()));
    }
    if let Some(visibility) = &filters.visibility {
        query = query.filter(Video::source_visibility.eq(visibility.as_str()));
    }
    if let Some(resolution) = &filters.resolution {
        if resolution == "portrait" {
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
    let videos = query.latest(Video::id).paginate(24).await?.with_query_string();

    let params = serde_json::json!({
        "sort": filters.sort,
        "source": filters.source,
        "visibility": filters.visibility,
        "files": filters.files,
        "resolution": filters.resolution,
        "mime_type": filters.mime_type,
    });
    Ok(view(
        "videos.index",
        data! {
            title => "Videos",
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
    if let Some(playlist_uuid) = &query.playlist {
        playlist = Playlist::query()
            .filter(Playlist::uuid.eq(playlist_uuid.as_str()))
            .has_where(Playlist::items, PlaylistItem::video_id.eq(video.id))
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
    let is_favorite = is_favorite(&request, "video", video.id).await?;
    let embed_html = if video.files.is_empty() && config.embed {
        crate::models::embed_html(&video, &video.channel, &request.host())
    } else {
        None
    };

    let title = video.title.clone();
    let description_html = Html::raw(format_description(&video.description));
    let mut rendered = view(
        "videos.show",
        data! {
            title,
            video,
            files,
            playlist,
            playlists,
            is_favorite,
        },
    );
    rendered = rendered.with_html("description_html", description_html);
    if let Some(embed_html) = embed_html {
        rendered = rendered.with_html("embed_html", Html::raw(embed_html));
    }
    Ok(rendered.into_response())
}
