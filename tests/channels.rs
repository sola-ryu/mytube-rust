//! Port of the PHP `ChannelsTest`.
use app::models::{Channel, Playlist, Video};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn youtube_channel() -> laravel::Result<Channel> {
    Channel::factory().create().await
}

async fn twitter_channel() -> laravel::Result<Channel> {
    Channel::factory()
        .state(|channel, _| channel.r#type("twitter"))
        .create()
        .await
}

#[laravel::test]
async fn the_channels_index_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;

    app.get("/channels")
        .await
        .assert_ok()
        .assert_view_is("channels.index")
        .assert_see(&channel.title);

    Ok(())
}

#[laravel::test]
async fn the_channel_about_page_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;

    app.get(format!("/channels/{}", channel.uuid))
        .await
        .assert_ok()
        .assert_view_is("channels.about")
        .assert_see(&channel.title)
        .assert_see("YouTube");

    Ok(())
}

#[laravel::test]
async fn the_channel_videos_page_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;
    let video = create!(Video::factory() {
        title: "Channel Video",
        channel: &channel,
    })
    .await?;

    app.get(format!("/channels/{}/videos", channel.uuid))
        .await
        .assert_ok()
        .assert_view_is("channels.videos")
        .assert_see(&video.title);

    Ok(())
}

#[laravel::test]
async fn the_channel_playlists_page_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;
    let playlist = create!(Playlist {
        channel: &channel,
        uuid: format!("PL{}", laravel::str::random(32)),
        title: "Channel Playlist",
        description: "A playlist on the channel.",
        published_at: laravel::now(),
    })
    .await?;

    app.get(format!("/channels/{}/playlists", channel.uuid))
        .await
        .assert_ok()
        .assert_view_is("channels.playlists")
        .assert_see(&playlist.title);

    Ok(())
}

#[laravel::test]
async fn a_twitter_channels_playlists_page_is_a_404(app: Application) -> laravel::Result<()> {
    let channel = twitter_channel().await?;

    app.get(format!("/channels/{}/playlists", channel.uuid))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_unknown_channel_uuid_is_a_404(app: Application) -> laravel::Result<()> {
    app.get("/channels/invalid-uuid").await.assert_not_found();

    app.get("/channels/invalid-uuid/videos").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_channel_search_page_finds_its_videos(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;
    let video = create!(Video::factory() {
        title: "ChannelSearchWord video",
        channel: &channel,
    })
    .await?;

    app.get(format!("/channels/{}/search?q=ChannelSearchWord", channel.uuid))
        .await
        .assert_ok()
        .assert_view_is("channels.search")
        .assert_see(&video.title);

    Ok(())
}

#[laravel::test]
async fn the_channel_source_filter_matches(app: Application) -> laravel::Result<()> {
    let youtube = youtube_channel().await?;
    let twitter = twitter_channel().await?;

    app.get("/channels?source=twitter")
        .await
        .assert_ok()
        .assert_see(&twitter.title)
        .assert_dont_see(&youtube.title);

    Ok(())
}
