use laravel::http::Query;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::support::playlist_cards;
use crate::models::{Channel, Playlist, PlaylistItem, Video, VideoFile};

pub async fn index() -> laravel::Result<Page> {
    let videos = Video::query()
        .with(Video::channel)
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height)
        .latest(Video::uuid)
        .limit(18)
        .get()
        .await?;
    let playlists = Playlist::query()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items)
        .latest(Playlist::uuid)
        .limit(6)
        .get()
        .await?;
    let playlists = playlist_cards(playlists).await?;
    let channels = Channel::query()
        .with_count(Channel::videos)
        .latest(Channel::uuid)
        .limit(5)
        .get()
        .await?;

    Ok(inertia::render("Home", props! { videos, playlists, channels }))
}

#[laravel::query]
pub struct SearchQuery {
    #[default]
    q: String,
}

pub async fn search(Query(query): Query<SearchQuery>) -> laravel::Result<Page> {
    let q = query.q.clone();
    // Search results can't carry aggregates directly (no `with_count` on
    // search queries), so load them onto the page items afterwards.
    // The PHP search view renders no pagination links, so the page items
    // are passed as plain lists.
    let mut videos = Video::search(&q)
        .with(Video::channel)
        .latest(Video::published_at)
        .paginate(24)
        .await?
        .into_items();
    videos.load_count(Video::files).await?;
    videos.load_max(Video::files, VideoFile::height).await?;
    let mut playlist_items = Playlist::search(&q)
        .with(Playlist::first_item.with(PlaylistItem::video))
        .latest(Playlist::created_at)
        .paginate(18)
        .await?
        .into_items();
    playlist_items.load_count(Playlist::items).await?;
    let playlists = playlist_cards(playlist_items).await?;
    let mut channels = Channel::search(&q)
        .latest(Channel::published_at)
        .paginate(15)
        .await?
        .into_items();
    channels.load_count(Channel::videos).await?;

    Ok(inertia::render("Search", props! { videos, playlists, channels, q }))
}
