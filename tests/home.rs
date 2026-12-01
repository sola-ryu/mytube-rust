//! Port of the PHP `HomeTest`: the home page and global search.
use app::models::{Channel, Video};
use app::seeders;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders(app: Application) -> laravel::Result<()> {
    app.seed(seeders::database).await;

    app.get("/")
        .await
        .assert_ok()
        .assert_view_is("home")
        .assert_see("Recent videos")
        .assert_see("Recent playlists")
        .assert_see("Recent channels");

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
        .assert_view_is("search")
        .assert_see(&video.title);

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
        .assert_see(&channel.title);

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
        .assert_see("No available videos")
        .assert_see("No available playlists")
        .assert_see("No available channels");

    Ok(())
}
