//! Port of the PHP `ChannelsTest`, re-based onto the ideal schema and the
//! Inertia + Svelte UI.
use app::models::{Channel, Playlist, SourceType, Video};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn youtube_channel() -> laravel::Result<Channel> {
    Channel::factory().create().await
}

async fn twitter_channel() -> laravel::Result<Channel> {
    Channel::factory()
        .state(|channel, _| channel.source_type(SourceType::Twitter))
        .create()
        .await
}

#[laravel::test]
async fn the_channels_index_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;

    app.get("/channels")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Channels/Index")
        .has_count("channels.data", 1)
        .equals("channels.data.0.title", channel.title);

    Ok(())
}

#[laravel::test]
async fn the_channel_about_page_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;

    app.get(format!("/channels/{}", channel.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Channels/Show")
        .equals("channel.title", channel.title)
        .equals("channel.source_type", "youtube");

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
        .assert_inertia()
        .component("Channels/Videos")
        .has_count("videos.data", 1)
        .equals("videos.data.0.title", video.title);

    Ok(())
}

#[laravel::test]
async fn the_channel_playlists_page_renders(app: Application) -> laravel::Result<()> {
    let channel = youtube_channel().await?;
    let playlist = create!(Playlist {
        channel: &channel,
        external_id: laravel::str::random(18),
        title: "Channel Playlist",
        description: "A playlist on the channel.",
    })
    .await?;

    app.get(format!("/channels/{}/playlists", channel.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Channels/Playlists")
        .has_count("playlists", 1)
        .equals("playlists.0.title", playlist.title);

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
        .assert_inertia()
        .component("Channels/Search")
        .has_count("videos.data", 1)
        .equals("videos.data.0.title", video.title);

    Ok(())
}

#[laravel::test]
async fn the_channel_source_filter_matches(app: Application) -> laravel::Result<()> {
    let youtube = youtube_channel().await?;
    let twitter = twitter_channel().await?;

    app.get("/channels?source=twitter")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Channels/Index")
        .has_count("channels.data", 1)
        .equals("channels.data.0.title", twitter.title);

    // The YouTube channel is not in the filtered list.
    assert_ne!(youtube.uuid, twitter.uuid);

    Ok(())
}
