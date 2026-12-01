use laravel::http::{Request, Response};
use laravel::prelude::*;

use crate::http::handlers::support::{is_favorite, playlist_card_page};
use crate::models::{Playlist, PlaylistItem, Video, VideoFile};

#[laravel::query]
pub struct PlaylistFilters {
    sort: Option<String>,
    /// PHP validates `type` but filters on `source`; `?type=` is ignored.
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
            .with("message", "The selected sort is invalid.")
            .with("messageType", "error")
            .into_response());
    }

    let mut query = Playlist::query()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items);
    if let Some(source) = &filters.source {
        query = query.has_where(Playlist::channel, crate::models::Channel::r#type.eq(source.as_str()));
    }
    let page = match sort.as_str() {
        "created_at" => query.latest(Playlist::created_at),
        _ => query.latest(Playlist::published_at),
    }
    .latest(Playlist::id)
    .paginate(24)
    .await?
    .with_query_string();
    let playlists = playlist_card_page(page).await?;

    Ok(view(
        "playlists.index",
        data! {
            title => "Playlists",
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
    let is_favorite = is_favorite(&request, "playlist", playlist.id).await?;
    let items = PlaylistItem::query()
        .filter(PlaylistItem::playlist_id.eq(playlist.id))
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
    let title = playlist.title.clone();
    Ok(view(
        "playlists.show",
        data! {
            title,
            playlist,
            items,
            is_favorite,
        },
    )
    .into_response())
}
