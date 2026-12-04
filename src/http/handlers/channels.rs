use laravel::config::Section;
use laravel::http::{Query, Request, Response};
use laravel::inertia::{self, props};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::config::mytube::MyTube;
use crate::delete::delete_channel;
use crate::http::handlers::support::{format_description, is_favorite, playlist_cards, playlist_cards_plain};
use crate::http::handlers::videos::parse_destroy_flag;
use crate::models::{Channel, Playlist, PlaylistItem, SourceType, Video, VideoFile};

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
            .with("status", "The selected sort is invalid.")
            .into_response());
    }

    let mut query = Channel::query().with_count(Channel::videos);
    if let Some(source) = &filters.source {
        // An unknown source matches nothing, as in PHP.
        match SourceType::from_name(source) {
            Some(source_type) => query = query.filter(Channel::source_type.eq(source_type)),
            None => query = query.filter(Channel::uuid.eq(Uuid::nil())),
        }
    }
    let channels = match sort.as_str() {
        "created_at" => query.latest(Channel::created_at),
        _ => query.latest(Channel::published_at),
    }
    .latest(Channel::uuid)
    .paginate(35)
    .await?
    .with_query_string();

    Ok(inertia::render(
        "Channels/Index",
        props! {
            channels,
            sort,
            source => filters.source,
        },
    )
    .into_response())
}

/// `GET /channels/{channel}` renders the about tab (PHP: `channels.about`).
pub async fn show(channel: Channel, request: Request) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.uuid).await?;
    let description_html = format_description(&channel.description);
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(inertia::render(
        "Channels/Show",
        props! {
            channel,
            videos_count,
            playlists_count,
            is_favorite,
            description_html,
        },
    )
    .into_response())
}

pub async fn videos(channel: Channel, request: Request) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.uuid).await?;
    let videos = channel
        .videos()
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height)
        .latest(Video::published_at)
        .latest(Video::uuid)
        .paginate(24)
        .await?
        .with_query_string();
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(inertia::render(
        "Channels/Videos",
        props! {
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
    let is_favorite = is_favorite(&request, "channel", channel.uuid).await?;
    if !channel.supports_playlists() {
        // PHP 404s here for sources without playlists (Twitter, Floatplane).
        return Err(laravel::abort(404));
    }
    let items = channel
        .playlists()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items)
        .latest(Playlist::created_at)
        .latest(Playlist::uuid)
        .get()
        .await?;
    let playlists = playlist_cards(items).await?;
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(inertia::render(
        "Channels/Playlists",
        props! {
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
    #[serde(default)]
    q: String,
}

pub async fn search(
    channel: Channel,
    Query(query): Query<ChannelSearchQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let is_favorite = is_favorite(&request, "channel", channel.uuid).await?;
    let q = query.q.clone();
    // Search queries can't carry aggregates, so load them onto the page
    // items and rebuild the paginator (the template renders its links).
    let page = Video::search(&q)
        .filter(Video::channel_id.eq(channel.uuid))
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
        .filter(Playlist::channel_id.eq(channel.uuid))
        .with(Playlist::first_item.with(PlaylistItem::video))
        .latest(Playlist::created_at)
        .get()
        .await?;
    items.load_count(Playlist::items).await?;
    let playlists = playlist_cards_plain(items);
    let videos_count = channel.videos().count().await?;
    let playlists_count = channel.playlists().count().await?;
    Ok(inertia::render(
        "Channels/Search",
        props! {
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

/// PHP `ChannelController::destroy` (admin-only, see routes): delete the
/// channel, with `?playlist_videos=1` deleting its playlists and their
/// videos, and `?files=1` unlinking local files. Flags ride in the
/// query string, as in `videos::destroy`.
#[laravel::query]
pub struct DestroyChannel {
    playlist_videos: Option<String>,
    files: Option<String>,
}

pub async fn destroy(
    channel: Channel,
    Query(flags): Query<DestroyChannel>,
    config: Section<MyTube>,
) -> laravel::Result<Response> {
    let playlist_videos = match parse_destroy_flag("playlist_videos", &flags.playlist_videos) {
        Ok(value) => value,
        Err(message) => return Ok(Redirect::back().with("status", message).into_response()),
    };
    let files = match parse_destroy_flag("files", &flags.files) {
        Ok(value) => value,
        Err(message) => return Ok(Redirect::back().with("status", message).into_response()),
    };
    delete_channel(&channel, playlist_videos, files, &config).await?;
    Ok(redirect!(self::index)
        .with("status", "Channel deleted.")
        .into_response())
}
