use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::support::playlist_cards;
use crate::models::{Channel, Playlist, PlaylistItem, Video, VideoFile};

pub async fn index() -> laravel::Result<View> {
    let videos = Video::query()
        .with(Video::channel)
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height)
        .latest(Video::id)
        .limit(18)
        .get()
        .await?;
    let playlists = Playlist::query()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items)
        .latest(Playlist::id)
        .limit(6)
        .get()
        .await?;
    let playlists = playlist_cards(playlists).await?;
    let channels = Channel::query()
        .with_count(Channel::videos)
        .latest(Channel::id)
        .limit(5)
        .get()
        .await?;

    Ok(view("home", data! { videos, playlists, channels }))
}

#[laravel::query]
pub struct SearchQuery {
    #[default]
    q: String,
}

pub async fn search(Query(query): Query<SearchQuery>) -> laravel::Result<View> {
    let q = query.q.clone();
    // Search results can't carry aggregates directly (no `with_count` on
    // search queries), so load them onto the page items afterwards.
    // The PHP search view renders no pagination links, so the page items
    // are passed as a plain list.
    let mut videos = Video::search(&q)
        .with(Video::channel)
        .latest(Video::published_at)
        .paginate(24)
        .await?
        .with_query_string()
        .into_items();
    videos.load_count(Video::files).await?;
    videos.load_max(Video::files, VideoFile::height).await?;
    let mut playlist_items = Playlist::search(&q)
        .with(Playlist::first_item.with(PlaylistItem::video))
        .latest(Playlist::published_at)
        .paginate(18)
        .await?
        .with_query_string()
        .into_items();
    playlist_items.load_count(Playlist::items).await?;
    let playlists = playlist_cards(playlist_items).await?;
    let mut channels = Channel::search(&q)
        .latest(Channel::published_at)
        .paginate(15)
        .await?
        .with_query_string()
        .into_items();
    channels.load_count(Channel::videos).await?;

    Ok(view("search", data! { videos, playlists, channels, q }))
}
