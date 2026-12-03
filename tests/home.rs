//! Port of the PHP `HomeTest`: the home page and global search.
//!
//! The spike asserted MiniJinja views and rendered HTML; the new UI is
//! Inertia + Svelte, so these assert the page component and props instead.
//! (Section headings and empty-state copy live in the Svelte components,
//! not in the server-rendered payload.)
use app::models::{Channel, Playlist, Video};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    create!(Video::factory() {
        title: "Home Video",
        channel: &channel,
    })
    .await?;
    create!(Playlist {
        channel: &channel,
        external_id: laravel::str::random(18),
        title: "Home Playlist",
        description: "A playlist for the home page.",
    })
    .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .has("videos")
        .has("playlists")
        .has("channels")
        .has_count("videos", 1)
        .equals("videos.0.title", "Home Video")
        .has_count("playlists", 1)
        .equals("playlists.0.title", "Home Playlist")
        .has_count("channels", 1)
        .equals("channels.0.title", channel.title);

    Ok(())
}

#[laravel::test]
async fn search_finds_a_video_by_title(app: Application) -> laravel::Result<()> {
    let video = create!(Video::factory() {
        title: "ZebraSearchWord video",
    })
    .await?;

    app.get("/search?q=ZebraSearchWord")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Search")
        .has_count("videos", 1)
        .equals("videos.0.title", video.title);

    Ok(())
}

#[laravel::test]
async fn search_finds_a_channel_by_title(app: Application) -> laravel::Result<()> {
    let channel = create!(Channel::factory() {
        title: "ZebraSearchWord channel",
    })
    .await?;

    app.get("/search?q=ZebraSearchWord")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Search")
        .has_count("channels", 1)
        .equals("channels.0.title", channel.title);

    Ok(())
}

#[laravel::test]
async fn search_with_no_match_shows_empty_sections(app: Application) -> laravel::Result<()> {
    create!(Video::factory() {
        title: "Something else entirely",
    })
    .await?;

    app.get("/search?q=ZebraSearchWord")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Search")
        .has_count("videos", 0)
        .has_count("playlists", 0)
        .has_count("channels", 0);

    Ok(())
}
