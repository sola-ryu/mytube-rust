use laravel::http::{Request, Response};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::view::Html;

use crate::http::handlers::support::{format_description, is_favorite, playlist_cards, playlist_cards_plain};
use crate::models::{Channel, Playlist, PlaylistItem, Video, VideoFile};

#[laravel::query]
pub struct ChannelFilters {
    sort: Option<String>,
    source: Option<String>,
}

pub async fn index(Query(filters): Query<ChannelFilters>) -> laravel::Result<Response> {
    // PHP validates `sort` and redirects back with errors when invalid;
    // reproduce as a redirect to the index with a flashed error.
    let sort = filters.sort.clone().unwrap_or_else(|| "published_at".into());
    if !matches!(sort.as_str(), "published_at" | "created_at") {
        return Ok(redirect!(self::index)
            .with("message", "The selected sort is invalid.")
            .with("messageType", "error")
            .into_response());
    }

    let mut query = Channel::query().with_count(Channel::videos);
    if let Some(source) = &filters.source {
        query = query.filter(Channel::r#type.eq(source.as_str()));
    }
    let channels = match sort.as_str() {
        "created_at" => query.latest(Channel::created_at),
        _ => query.latest(Channel::published_at),
    }
    .latest(Channel::id)
    .paginate(35)
    .await?
    .with_query_string();

    Ok(view(
        "channels.index",
        data! {
            title => "Channels",
            channels,
            sort,
            source => filters.source,
        },
    )
    .into_response())
}

/// `GET /channels/{channel}` renders the about tab (PHP: `channels.about`).
pub async fn show(channel: Channel, request: Request) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.id).await?;
    let title = channel.title.clone();
    let description_html = Html::raw(format_description(&channel.description));
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(view(
        "channels.about",
        data! {
            title,
            channel,
            videos_count,
            playlists_count,
            is_favorite,
        },
    )
    .with_html("description_html", description_html)
    .into_response())
}

pub async fn videos(channel: Channel, request: Request) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.id).await?;
    let videos = channel
        .videos()
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height)
        .latest(Video::published_at)
        .latest(Video::id)
        .paginate(24)
        .await?
        .with_query_string();
    let title = channel.title.clone();
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(view(
        "channels.videos",
        data! {
            title,
            channel,
            videos,
            videos_count,
            playlists_count,
            is_favorite,
        },
    )
    .into_response())
}

pub async fn playlists(channel: Channel, request: Request) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.id).await?;
    if !channel.supports_playlists() {
        // PHP 404s here for sources without playlists (Twitter, Floatplane).
        return Err(laravel::abort(404));
    }
    let items = channel
        .playlists()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items)
        .latest(Playlist::published_at)
        .latest(Playlist::id)
        .get()
        .await?;
    let playlists = playlist_cards(items).await?;
    let title = channel.title.clone();
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(view(
        "channels.playlists",
        data! {
            title,
            channel,
            playlists,
            videos_count,
            playlists_count,
            is_favorite,
        },
    )
    .into_response())
}

#[laravel::query]
pub struct ChannelSearchQuery {
    #[default]
    q: String,
}

pub async fn search(
    channel: Channel,
    Query(query): Query<ChannelSearchQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.id).await?;
    let q = query.q.clone();
    // Search queries can't carry aggregates, so load them onto the page
    // items and rebuild the paginator (the template renders its links).
    let page = Video::search(&q)
        .filter(Video::channel_id.eq(channel.id))
        .with(Video::channel)
        .latest(Video::published_at)
        .paginate(24)
        .await?;
    let (total, per_page, current_page) = (page.total(), page.per_page(), page.current_page());
    let mut videos = page.into_items();
    videos.load_count(Video::files).await?;
    videos.load_max(Video::files, VideoFile::height).await?;
    let videos = Paginator::new(videos, total, per_page, current_page).with_query_string();
    let mut items = Playlist::search(&q)
        .filter(Playlist::channel_id.eq(channel.id))
        .with(Playlist::first_item.with(PlaylistItem::video))
        .latest(Playlist::published_at)
        .get()
        .await?;
    items.load_count(Playlist::items).await?;
    let playlists = playlist_cards_plain(items);
    let title = channel.title.clone();
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(view(
        "channels.search",
        data! {
            title,
            channel,
            videos,
            playlists,
            channelQ => q,
            videos_count,
            playlists_count,
            is_favorite,
        },
    )
    .into_response())
}
