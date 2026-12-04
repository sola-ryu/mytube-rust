use laravel::config::Section;
use laravel::http::{Query, Request, Response};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::config::mytube::MyTube;
use crate::delete::delete_playlist;
use crate::http::handlers::support::{is_favorite, playlist_card_page};
use crate::http::handlers::videos::parse_destroy_flag;
use crate::models::{Channel, Playlist, PlaylistItem, SourceType, Video, VideoFile};

#[laravel::query]
pub struct PlaylistFilters {
    sort: Option<String>,
    /// PHP validates `type` but filters on `source`; `?type=` is ignored.
    /// Kept because the ideal schema makes it free: the field is parsed
    /// and dropped.
    #[allow(dead_code)]
    r#type: Option<String>,
    source: Option<String>,
}

pub async fn index(Query(filters): Query<PlaylistFilters>) -> laravel::Result<Response> {
    // PHP validates `sort` and redirects back with errors when invalid;
    // reproduce as a redirect to the index with a flashed error.
    let sort = filters.sort.clone().unwrap_or_else(|| "published_at".into());
    if !matches!(sort.as_str(), "published_at" | "created_at") {
        return Ok(redirect!(self::index)
            .with("status", "The selected sort is invalid.")
            .into_response());
    }

    let mut query = Playlist::query()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items);
    if let Some(source) = &filters.source {
        // An unknown source matches nothing, as in PHP.
        match SourceType::from_name(source) {
            Some(source_type) => {
                query = query.has_where(Playlist::channel, Channel::source_type.eq(source_type));
            }
            None => query = query.filter(Playlist::uuid.eq(Uuid::nil())),
        }
    }
    let page = match sort.as_str() {
        "created_at" => query.latest(Playlist::created_at),
        _ => query.latest(Playlist::created_at),
    }
    .latest(Playlist::uuid)
    .paginate(24)
    .await?
    .with_query_string();
    let playlists = playlist_card_page(page).await?;

    Ok(inertia::render(
        "Playlists/Index",
        props! {
            playlists,
            sort,
            source => filters.source,
        },
    )
    .into_response())
}

pub async fn show(playlist: Playlist, request: Request) -> laravel::Result<Response> {
    let mut playlist = playlist;
    playlist.load(Playlist::channel).await?;
    let is_favorite = is_favorite(&request, "playlist", playlist.uuid).await?;
    let items = PlaylistItem::query()
        .filter(PlaylistItem::playlist_id.eq(playlist.uuid))
        .with(PlaylistItem::video.query(|videos| {
            videos
                .with(Video::channel)
                .with_count(Video::files)
                .with_max(Video::files, VideoFile::height)
        }))
        .order_by(PlaylistItem::position)
        .paginate(24)
        .await?
        .with_query_string();
    Ok(inertia::render(
        "Playlists/Show",
        props! {
            playlist,
            items,
            is_favorite,
        },
    )
    .into_response())
}

/// PHP `PlaylistController::destroy` (admin-only, see routes): delete the
/// playlist, with `?videos=1` deleting the videos in it and `?files=1`
/// unlinking their local files. Flags ride in the query string, as in
/// `videos::destroy`.
#[laravel::query]
pub struct DestroyPlaylist {
    videos: Option<String>,
    files: Option<String>,
}

pub async fn destroy(
    playlist: Playlist,
    Query(flags): Query<DestroyPlaylist>,
    config: Section<MyTube>,
) -> laravel::Result<Response> {
    let videos = match parse_destroy_flag("videos", &flags.videos) {
        Ok(value) => value,
        Err(message) => return Ok(Redirect::back().with("status", message).into_response()),
    };
    let files = match parse_destroy_flag("files", &flags.files) {
        Ok(value) => value,
        Err(message) => return Ok(Redirect::back().with("status", message).into_response()),
    };
    delete_playlist(&playlist, videos, files, &config).await?;
    Ok(redirect!(self::index)
        .with("status", "Playlist deleted.")
        .into_response())
}
