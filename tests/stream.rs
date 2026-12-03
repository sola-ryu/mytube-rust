//! The playback proxy from Spike H: `GET /stream/{video}` streams the
//! video's best local file with HTTP Range support, auth-gated with a
//! plain 401 for guests (never a login redirect, which a `<video>`
//! element cannot follow).
use app::models::{Channel, User, Video, VideoFile};
use laravel::model::create;
use laravel::testing::prelude::*;

const CONTENT: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijklmnopqrstuvwxyzABCDEF";

fn temp_file(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("mytube-stream-test-{name}"));
    std::fs::write(&path, CONTENT).expect("write temp video file");
    path
}

async fn video_with_real_file() -> laravel::Result<(Video, std::path::PathBuf)> {
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "Stream Video",
        channel: &channel,
    })
    .await?;
    let path = temp_file(&video.uuid.to_string());
    create!(VideoFile {
        video: &video,
        path: path.to_string_lossy().to_string(),
        mime_type: "video/mp4",
        width: 1280,
        height: 720,
    })
    .await?;
    Ok((video, path))
}

#[laravel::test]
async fn guests_get_a_401_not_a_redirect(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "Guest Stream Video",
        channel: &channel,
    })
    .await?;

    app.get(format!("/stream/{}", video.uuid)).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_video_without_files_is_a_404(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "No File Video",
        channel: &channel,
    })
    .await?;

    app.get(format!("/stream/{}", video.uuid))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_full_get_streams_the_file(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (video, path) = video_with_real_file().await?;

    app.get(format!("/stream/{}", video.uuid))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see(CONTENT);

    std::fs::remove_file(path).ok();
    Ok(())
}

#[laravel::test]
async fn a_range_request_returns_partial_content(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (video, path) = video_with_real_file().await?;
    let len = CONTENT.len();

    app.get(format!("/stream/{}", video.uuid))
        .acting_as(&user)
        .header("range", "bytes=0-99")
        .await
        .assert_status(206)
        .assert_header("content-range", format!("bytes 0-99/{len}").as_str())
        .assert_header("content-length", "100")
        .assert_see(&CONTENT[..100]);

    std::fs::remove_file(path).ok();
    Ok(())
}

fn app_with_direct_playback() -> Application {
    app::testing::configure()
        .with_envs([("VIDEO_FILE_PLAYBACK", "direct")])
        .create()
}

#[laravel::test(app = app_with_direct_playback)]
async fn direct_link_mode_points_the_player_at_the_mapped_url(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "Direct Link Video",
        channel: &channel,
    })
    .await?;
    create!(VideoFile {
        video: &video,
        path: "/storage/Videos/direct.mp4",
        mime_type: "video/mp4",
        width: 1280,
        height: 720,
    })
    .await?;

    app.get(format!("/videos/{}", video.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("stream_url", "https://videos.example.com/~user/videos/direct.mp4");

    Ok(())
}
