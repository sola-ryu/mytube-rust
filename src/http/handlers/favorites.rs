use laravel::auth::Authenticated;
use laravel::db::col;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::http::handlers::support::playlist_card_page;
use crate::models::{Channel, Playlist, PlaylistItem, User, Video, VideoFile};

/// The favorites index (PHP `FavoritesController::index`, auth-gated).
/// Favorites are newest-first by when they were favorited.
pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let videos = user
        .favorite_videos()
        .query()
        .with(Video::channel)
        .with_count(Video::files)
        .with_max(Video::files, VideoFile::height)
        .order_by(col("user_favorite_videos.created_at").desc())
        .paginate(36)
        .await?
        .with_query_string();
    let page = user
        .favorite_playlists()
        .query()
        .with(Playlist::first_item.with(PlaylistItem::video))
        .with_count(Playlist::items)
        .order_by(col("user_favorite_playlists.created_at").desc())
        .paginate(24)
        .await?
        .with_query_string();
    let playlists = playlist_card_page(page).await?;
    let channels = user
        .favorite_channels()
        .query()
        .with_count(Channel::videos)
        .order_by(col("user_favorite_channels.created_at").desc())
        .paginate(20)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "Favorites/Index",
        props! { videos, playlists, channels },
    ))
}

/// PHP `FavoritesController::toggleVideo`: sets the favorite state rather
/// than flipping it — `value` defaults to true (attach), false detaches.
/// An Inertia redirect back, so the page re-renders with the updated
/// `is_favorite` prop. An unknown uuid is a 404 (PHP validated `exists`
/// and answered 422).
#[laravel::input]
#[validate(authenticated)]
pub struct Toggle {
    uuid: String,
    #[serde(default = "default_true")]
    value: bool,
}

fn default_true() -> bool {
    true
}

pub async fn toggle_video(user: Authenticated<User>, form: Valid<Toggle>) -> laravel::Result<Redirect> {
    let Ok(uuid) = Uuid::parse_str(&form.uuid) else {
        return Err(laravel::abort(404));
    };
    let Some(video) = Video::query().filter(Video::uuid.eq(uuid)).first().await? else {
        return Err(laravel::abort(404));
    };
    if form.value {
        user.favorite_videos().attach(&video).await?;
    } else {
        user.favorite_videos().detach(&video).await?;
    }
    Ok(Redirect::back())
}

pub async fn toggle_playlist(user: Authenticated<User>, form: Valid<Toggle>) -> laravel::Result<Redirect> {
    let Ok(uuid) = Uuid::parse_str(&form.uuid) else {
        return Err(laravel::abort(404));
    };
    let Some(playlist) = Playlist::query().filter(Playlist::uuid.eq(uuid)).first().await? else {
        return Err(laravel::abort(404));
    };
    if form.value {
        user.favorite_playlists().attach(&playlist).await?;
    } else {
        user.favorite_playlists().detach(&playlist).await?;
    }
    Ok(Redirect::back())
}

pub async fn toggle_channel(user: Authenticated<User>, form: Valid<Toggle>) -> laravel::Result<Redirect> {
    let Ok(uuid) = Uuid::parse_str(&form.uuid) else {
        return Err(laravel::abort(404));
    };
    let Some(channel) = Channel::query().filter(Channel::uuid.eq(uuid)).first().await? else {
        return Err(laravel::abort(404));
    };
    if form.value {
        user.favorite_channels().attach(&channel).await?;
    } else {
        user.favorite_channels().detach(&channel).await?;
    }
    Ok(Redirect::back())
}
