//! Delete endpoints (follow-up after Phase 5): PHP's admin-only
//! `destroy` routes for videos (`files` flag), channels
//! (`playlist_videos` + `files` flags), and playlists (`videos` +
//! `files` flags) — rows, dependent rows, and (with the flag) disk
//! files all go; a remote thumbnail URL is never unlinked.

use std::fs;
use std::path::PathBuf;

use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{Channel, Playlist, PlaylistItem, Role, User, Video, VideoFile};

/// The media root the test app maps to a public URL — files under here
/// are unlinkable; anything outside it is not.
fn media_dir() -> PathBuf {
    std::env::temp_dir().join("mytube-test-delete-media")
}

fn app_with_media_prefix() -> Application {
    let dir = media_dir();
    fs::create_dir_all(&dir).unwrap();
    app::testing::configure()
        .with_envs([
            ("VIDEO_FILE_FILESYSTEM_PREFIXES", dir.to_str().unwrap()),
            ("VIDEO_FILE_URL_PREFIXES", "https://videos.example.com/~user/videos/"),
        ])
        .create()
}

/// One test's corner of the media root (unique per test so parallel
/// tests never share a file).
fn test_dir(name: &str) -> PathBuf {
    let dir = media_dir().join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

async fn admin_user() -> laravel::Result<User> {
    create!(User::factory() { role: Role::Admin }).await
}

async fn regular_user() -> laravel::Result<User> {
    User::factory().create().await
}

fn real_file(dir: &std::path::Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, "fake video bytes").unwrap();
    path
}

async fn video_with_file(dir: &std::path::Path, name: &str) -> laravel::Result<(Video, PathBuf)> {
    let video = Video::factory().create().await?;
    let path = real_file(dir, name);
    create!(VideoFile {
        video: &video,
        path: path.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
    })
    .await?;
    Ok((video, path))
}

async fn video_exists(uuid: laravel::str::Uuid) -> laravel::Result<bool> {
    Ok(Video::query().filter(Video::uuid.eq(uuid)).first().await?.is_some())
}

#[laravel::test(app = app_with_media_prefix)]
async fn admin_can_delete_a_video_rows_only(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let user = regular_user().await?;
    let dir = test_dir("video-rows-only");
    let (video, path) = video_with_file(&dir, "video.mp4").await?;
    let playlist = Playlist::factory().create().await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &video,
    })
    .await?;
    user.favorite_videos().attach(&video).await?;

    app.delete(format!("/videos/{}", video.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/videos");

    assert!(!video_exists(video.uuid).await?);
    assert_eq!(VideoFile::query().count().await?, 0);
    assert_eq!(PlaylistItem::query().count().await?, 0);
    assert!(user.favorite_videos().get().await?.is_empty());
    // Rows only: the file stays on disk.
    assert!(path.is_file());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn admin_can_delete_a_video_with_its_files(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let dir = test_dir("video-with-files");
    let (video, path) = video_with_file(&dir, "video.mp4").await?;

    app.delete(format!("/videos/{}?files=1", video.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/videos");

    assert!(!video_exists(video.uuid).await?);
    assert_eq!(VideoFile::query().count().await?, 0);
    assert!(!path.exists());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn delete_unlinks_a_local_thumbnail_but_not_a_remote_one(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let dir = test_dir("video-thumbnail");
    let (video, _path) = video_with_file(&dir, "video.mp4").await?;
    let thumb_path = real_file(&dir, "thumb.jpg");
    let mut video = video.clone();
    laravel::model::update!(video {
        thumbnail_url: Some(format!(
            "https://videos.example.com/~user/videos/{}",
            thumb_path.strip_prefix(media_dir()).unwrap().to_string_lossy()
        )),
        poster_url: Some("https://i.ytimg.com/vi/3U8utWFgIpA/maxresdefault.jpg".to_string()),
    })
    .await?;

    app.delete(format!("/videos/{}", video.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/videos");

    assert!(!thumb_path.exists());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn non_admin_gets_403_and_guest_is_redirected(app: Application) -> laravel::Result<()> {
    let user = regular_user().await?;
    let video = Video::factory().create().await?;

    app.delete(format!("/videos/{}", video.uuid))
        .acting_as(&user)
        .await
        .assert_status(403);
    app.delete(format!("/videos/{}", video.uuid))
        .await
        .assert_redirect_to("/login");

    assert!(video_exists(video.uuid).await?);
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn deleting_an_unknown_video_is_404(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    app.delete(format!("/videos/{}", laravel::str::Uuid::nil()))
        .acting_as(&admin)
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn invalid_flag_redirects_back_with_an_error(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let video = Video::factory().create().await?;

    let from = format!("/videos/{}", video.uuid);
    app.delete(format!("/videos/{}?files=maybe", video.uuid))
        .acting_as(&admin)
        .from(&from)
        .await
        .assert_redirect_to(from);

    assert!(video_exists(video.uuid).await?);
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn admin_can_delete_a_channel_with_playlist_videos_and_files(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let user = regular_user().await?;
    let dir = test_dir("channel-full");
    let channel = Channel::factory().create().await?;
    let (in_playlist, in_playlist_path) = {
        let (video, path) = video_with_file(&dir, "in-playlist.mp4").await?;
        let mut video = video;
        laravel::model::update!(video {
            channel_id: Some(channel.uuid),
        })
        .await?;
        (video, path)
    };
    let (standalone, standalone_path) = {
        let (video, path) = video_with_file(&dir, "standalone.mp4").await?;
        let mut video = video;
        laravel::model::update!(video {
            channel_id: Some(channel.uuid),
        })
        .await?;
        (video, path)
    };
    let playlist = create!(Playlist {
        channel: &channel,
        external_id: laravel::str::random(18),
        title: "Channel Playlist",
        description: "A playlist of the channel.",
    })
    .await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &in_playlist,
    })
    .await?;
    user.favorite_channels().attach(&channel).await?;

    app.delete(format!("/channels/{}?playlist_videos=1&files=1", channel.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/channels");

    assert!(
        Channel::query()
            .filter(Channel::uuid.eq(channel.uuid))
            .first()
            .await?
            .is_none()
    );
    assert_eq!(Playlist::query().count().await?, 0);
    assert_eq!(Video::query().count().await?, 0);
    assert_eq!(VideoFile::query().count().await?, 0);
    assert!(user.favorite_channels().get().await?.is_empty());
    assert!(!in_playlist_path.exists());
    assert!(!standalone_path.exists());
    let _ = standalone;

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn channel_delete_without_flags_keeps_files_on_disk(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let dir = test_dir("channel-rows-only");
    let channel = Channel::factory().create().await?;
    let (video, path) = video_with_file(&dir, "video.mp4").await?;
    let mut video = video;
    laravel::model::update!(video {
        channel_id: Some(channel.uuid),
    })
    .await?;

    app.delete(format!("/channels/{}", channel.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/channels");

    assert!(
        Channel::query()
            .filter(Channel::uuid.eq(channel.uuid))
            .first()
            .await?
            .is_none()
    );
    assert_eq!(Video::query().count().await?, 0);
    assert!(path.is_file());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn admin_can_delete_a_playlist_with_its_videos(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let user = regular_user().await?;
    let dir = test_dir("playlist-with-videos");
    let playlist = Playlist::factory().create().await?;
    let (first, first_path) = video_with_file(&dir, "first.mp4").await?;
    let (second, second_path) = video_with_file(&dir, "second.mp4").await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &first,
    })
    .await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &second,
    })
    .await?;
    user.favorite_playlists().attach(&playlist).await?;

    app.delete(format!("/playlists/{}?videos=1&files=1", playlist.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/playlists");

    assert!(
        Playlist::query()
            .filter(Playlist::uuid.eq(playlist.uuid))
            .first()
            .await?
            .is_none()
    );
    assert_eq!(Video::query().count().await?, 0);
    assert_eq!(PlaylistItem::query().count().await?, 0);
    assert!(user.favorite_playlists().get().await?.is_empty());
    assert!(!first_path.exists());
    assert!(!second_path.exists());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test(app = app_with_media_prefix)]
async fn playlist_delete_without_videos_keeps_the_videos(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let dir = test_dir("playlist-rows-only");
    let playlist = Playlist::factory().create().await?;
    let (video, path) = video_with_file(&dir, "video.mp4").await?;
    create!(PlaylistItem {
        playlist: &playlist,
        video: &video,
    })
    .await?;

    app.delete(format!("/playlists/{}", playlist.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/playlists");

    assert!(
        Playlist::query()
            .filter(Playlist::uuid.eq(playlist.uuid))
            .first()
            .await?
            .is_none()
    );
    assert_eq!(PlaylistItem::query().count().await?, 0);
    assert!(video_exists(video.uuid).await?);
    assert!(path.is_file());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}
