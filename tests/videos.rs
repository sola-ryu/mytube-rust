//! Port of the PHP `VideosTest`, plus the index filter behaviour.
use app::models::{Channel, Playlist, PlaylistItem, User, Video, VideoFile};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn channel() -> laravel::Result<Channel> {
    Channel::factory().create().await
}

async fn video_with_title(title: &str, channel: &Channel) -> laravel::Result<Video> {
    create!(Video::factory() {
        title: title,
        channel: channel,
    })
    .await
}

#[laravel::test]
async fn the_videos_index_renders(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    video_with_title("Index Video", &channel).await?;

    app.get("/videos")
        .await
        .assert_ok()
        .assert_view_is("videos.index")
        .assert_see("Index Video");

    Ok(())
}

#[laravel::test]
async fn the_video_show_page_renders(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    let video = video_with_title("Show Video", &channel).await?;

    app.get(format!("/videos/{}", video.uuid))
        .await
        .assert_ok()
        .assert_view_is("videos.show")
        .assert_see("Show Video");

    Ok(())
}

#[laravel::test]
async fn an_unknown_video_uuid_is_a_404(app: Application) -> laravel::Result<()> {
    app.get("/videos/invalid-uuid").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_invalid_sort_redirects_with_a_flash_message(app: Application) -> laravel::Result<()> {
    app.get("/videos?sort=bogus").await.assert_redirect_to("/videos");

    app.get("/videos?sort=bogus")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("The selected sort is invalid.");

    Ok(())
}

#[laravel::test]
async fn an_invalid_visibility_redirects(app: Application) -> laravel::Result<()> {
    app.get("/videos?visibility=bogus").await.assert_redirect_to("/videos");

    Ok(())
}

#[laravel::test]
async fn the_source_filter_matches_source_type(app: Application) -> laravel::Result<()> {
    let youtube = channel().await?;
    let twitch = Channel::factory()
        .state(|channel, _| channel.r#type("twitch"))
        .create()
        .await?;
    video_with_title("YouTube Video", &youtube).await?;
    let twitch_video = create!(Video::factory() {
        title: "Twitch Video",
        channel: &twitch,
        source_type: "twitch",
    })
    .await?;

    app.get("/videos?source=twitch")
        .await
        .assert_ok()
        .assert_see("Twitch Video")
        .assert_dont_see("YouTube Video");

    // The show page links a Twitch video to Twitch, not YouTube.
    let twitch_url = format!("https://www.twitch.tv/videos/{}", twitch_video.uuid);
    app.get(format!("/videos/{}", twitch_video.uuid))
        .await
        .assert_ok()
        .assert_see(&twitch_url);

    Ok(())
}

#[laravel::test]
async fn the_visibility_filter_matches(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    video_with_title("Public Video", &channel).await?;
    create!(Video::factory() {
        title: "Private Video",
        channel: &channel,
        source_visibility: "private",
    })
    .await?;

    app.get("/videos?visibility=private")
        .await
        .assert_ok()
        .assert_see("Private Video")
        .assert_dont_see("Public Video");

    Ok(())
}

#[laravel::test]
async fn the_files_filter_matches_videos_with_and_without_files(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    let with_files = video_with_title("With Files Video", &channel).await?;
    video_with_title("Without Files Video", &channel).await?;
    create!(VideoFile {
        video: &with_files,
        path: "/storage/Videos/with-files.mp4",
        mime_type: "video/mp4",
        width: 1280,
        height: 720,
    })
    .await?;

    app.get("/videos?files=true")
        .await
        .assert_ok()
        .assert_see("With Files Video")
        .assert_dont_see("Without Files Video");

    app.get("/videos?files=false")
        .await
        .assert_ok()
        .assert_see("Without Files Video")
        .assert_dont_see("With Files Video");

    Ok(())
}

#[laravel::test]
async fn the_resolution_filter_matches_height_and_portrait(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    let hd = video_with_title("HD Video", &channel).await?;
    let portrait = video_with_title("Portrait Video", &channel).await?;
    create!(VideoFile {
        video: &hd,
        path: "/storage/Videos/hd.mp4",
        mime_type: "video/mp4",
        width: 1280,
        height: 720,
    })
    .await?;
    create!(VideoFile {
        video: &portrait,
        path: "/storage/Videos/portrait.mp4",
        mime_type: "video/mp4",
        width: 720,
        height: 1280,
    })
    .await?;

    app.get("/videos?resolution=720")
        .await
        .assert_ok()
        .assert_see("HD Video")
        .assert_dont_see("Portrait Video");

    // PHP's "portrait" is `height < width`, so it matches the landscape
    // file, not the portrait one; the spike reproduces that faithfully.
    app.get("/videos?resolution=portrait")
        .await
        .assert_ok()
        .assert_see("HD Video")
        .assert_dont_see("Portrait Video");

    Ok(())
}

#[laravel::test]
async fn the_mime_type_filter_matches(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    let video = video_with_title("MP4 Video", &channel).await?;
    create!(VideoFile {
        video: &video,
        path: "/storage/Videos/clip.mp4",
        mime_type: "video/mp4",
        width: 1280,
        height: 720,
    })
    .await?;

    app.get("/videos?mime_type=video/mp4")
        .await
        .assert_ok()
        .assert_see("MP4 Video");

    app.get("/videos?mime_type=video/webm")
        .await
        .assert_ok()
        .assert_dont_see("MP4 Video")
        .assert_see("No available videos");

    Ok(())
}

#[laravel::test]
async fn the_show_page_lists_a_video_in_its_playlist(app: Application) -> laravel::Result<()> {
    let channel = channel().await?;
    let video = video_with_title("Playlist Video", &channel).await?;
    let playlist = create!(Playlist {
        channel: &channel,
        uuid: format!("PL{}", laravel::str::random(32)),
        title: "Show Playlist",
        description: "A playlist for the show page.",
        published_at: laravel::now(),
    })
    .await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &video,
        uuid: laravel::str::random(30),
        position: 0,
    })
    .await?;

    app.get(format!("/videos/{}?playlist={}", video.uuid, playlist.uuid))
        .await
        .assert_ok()
        .assert_see("Show Playlist")
        .assert_see("Playlist Video");

    Ok(())
}

#[laravel::test]
async fn the_favorite_toggle_reflects_the_users_favorites(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = channel().await?;
    let favorite = video_with_title("Favorite Video", &channel).await?;
    let other = video_with_title("Other Video", &channel).await?;
    user.favorite_videos().attach(&favorite).await?;

    app.get(format!("/videos/{}", favorite.uuid))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see(":is-favorite=\"true\"");

    app.get(format!("/videos/{}", other.uuid))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see(":is-favorite=\"false\"");

    Ok(())
}
