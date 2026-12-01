//! Port of the PHP `PlaylistsTest`, plus the `source`/`type` quirk.
use app::models::{Channel, Playlist, PlaylistItem, Video};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn playlist_on(channel: &Channel, title: &str) -> laravel::Result<Playlist> {
    create!(Playlist {
        channel: channel,
        uuid: format!("PL{}", laravel::str::random(32)),
        title: title,
        description: "A playlist for the index tests.",
        published_at: laravel::now(),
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
        .assert_view_is("playlists.index")
        .assert_see(&playlist.title);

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
        uuid: laravel::str::random(30),
        position: 0,
    })
    .await?;

    app.get(format!("/playlists/{}", playlist.uuid))
        .await
        .assert_ok()
        .assert_view_is("playlists.show")
        .assert_see("Show Playlist")
        .assert_see("Playlist Item Video")
        .assert_see("1 video");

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
        .state(|channel, _| channel.r#type("twitch"))
        .create()
        .await?;
    playlist_on(&youtube, "YouTube Playlist").await?;
    playlist_on(&twitch, "Twitch Playlist").await?;

    app.get("/playlists?source=twitch")
        .await
        .assert_ok()
        .assert_see("Twitch Playlist")
        .assert_dont_see("YouTube Playlist");

    Ok(())
}

#[laravel::test]
async fn the_type_param_is_ignored_and_source_wins(app: Application) -> laravel::Result<()> {
    // PHP validates `type` but filters on `source`, so `?type=` alone
    // changes nothing, and `?source=` decides even when `?type=` differs.
    let youtube = Channel::factory().create().await?;
    let twitch = Channel::factory()
        .state(|channel, _| channel.r#type("twitch"))
        .create()
        .await?;
    playlist_on(&youtube, "YouTube Playlist").await?;
    playlist_on(&twitch, "Twitch Playlist").await?;

    app.get("/playlists?type=youtube")
        .await
        .assert_ok()
        .assert_see("YouTube Playlist")
        .assert_see("Twitch Playlist");

    app.get("/playlists?type=youtube&source=twitch")
        .await
        .assert_ok()
        .assert_see("Twitch Playlist")
        .assert_dont_see("YouTube Playlist");

    Ok(())
}
