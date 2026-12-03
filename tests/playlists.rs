//! Port of the PHP `PlaylistsTest`, plus the `source`/`type` quirk,
//! re-based onto the ideal schema and the Inertia + Svelte UI.
use app::models::{Channel, Playlist, PlaylistItem, SourceType, Video};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn playlist_on(channel: &Channel, title: &str) -> laravel::Result<Playlist> {
    create!(Playlist {
        channel: channel,
        external_id: laravel::str::random(18),
        title: title,
        description: "A playlist for the index tests.",
    })
    .await
}

#[laravel::test]
async fn the_playlists_index_renders(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    let playlist = playlist_on(&channel, "Index Playlist").await?;

    app.get("/playlists")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Playlists/Index")
        .has_count("playlists.data", 1)
        .equals("playlists.data.0.title", playlist.title);

    Ok(())
}

#[laravel::test]
async fn the_playlist_show_page_renders_its_items(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    let playlist = playlist_on(&channel, "Show Playlist").await?;
    let video = create!(Video::factory() {
        title: "Playlist Item Video",
        channel: &channel,
    })
    .await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &video,
        position: 0,
    })
    .await?;

    app.get(format!("/playlists/{}", playlist.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Playlists/Show")
        .equals("playlist.title", "Show Playlist")
        .equals("items.total", 1)
        .has_count("items.data", 1)
        .equals("items.data.0.video.title", "Playlist Item Video");

    Ok(())
}

#[laravel::test]
async fn an_unknown_playlist_uuid_is_a_404(app: Application) -> laravel::Result<()> {
    app.get("/playlists/invalid-uuid").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_source_filter_matches_the_channels_type(app: Application) -> laravel::Result<()> {
    let youtube = Channel::factory().create().await?;
    let twitch = Channel::factory()
        .state(|channel, _| channel.source_type(SourceType::Twitch))
        .create()
        .await?;
    playlist_on(&youtube, "YouTube Playlist").await?;
    playlist_on(&twitch, "Twitch Playlist").await?;

    app.get("/playlists?source=twitch")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Playlists/Index")
        .has_count("playlists.data", 1)
        .equals("playlists.data.0.title", "Twitch Playlist");

    Ok(())
}

#[laravel::test]
async fn the_type_param_is_ignored_and_source_wins(app: Application) -> laravel::Result<()> {
    // PHP validates `type` but filters on `source`, so `?type=` alone
    // changes nothing, and `?source=` decides even when `?type=` differs.
    let youtube = Channel::factory().create().await?;
    let twitch = Channel::factory()
        .state(|channel, _| channel.source_type(SourceType::Twitch))
        .create()
        .await?;
    playlist_on(&youtube, "YouTube Playlist").await?;
    playlist_on(&twitch, "Twitch Playlist").await?;

    app.get("/playlists?type=youtube")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Playlists/Index")
        .has_count("playlists.data", 2);

    app.get("/playlists?type=youtube&source=twitch")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("playlists.data", 1)
        .equals("playlists.data.0.title", "Twitch Playlist");

    Ok(())
}
