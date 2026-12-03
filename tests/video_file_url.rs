//! Port of the PHP `VideoFileUrlTest`, adapted to the spike's
//! prefix-mappings-only decision: a path with no matching prefix has no
//! URL at all, instead of PHP's `/storage/videos/{sha1}/...` fallback.
//!
//! The test environment maps `/storage/Videos` to
//! `https://videos.example.com/~user/videos/` (see `src/testing.rs`).
//! Re-based onto the ideal schema and the Inertia UI: the file URLs are
//! asserted on the show page's `files` prop.
use app::models::{Channel, Video, VideoFile};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn video_with_file(path: &str) -> laravel::Result<Video> {
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "File URL Video",
        channel: &channel,
    })
    .await?;
    create!(VideoFile {
        video: &video,
        path: path,
        mime_type: "video/mp4",
        width: 1280,
        height: 720,
    })
    .await?;
    Ok(video)
}

#[laravel::test]
async fn a_matching_prefix_maps_to_the_public_url(app: Application) -> laravel::Result<()> {
    let video = video_with_file("/storage/Videos/example.mp4").await?;

    app.get(format!("/videos/{}", video.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("files.0.url", "https://videos.example.com/~user/videos/example.mp4")
        // Proxy mode is the default: the player streams through /stream.
        .equals("stream_url", format!("/stream/{}", video.uuid));

    Ok(())
}

#[laravel::test]
async fn a_subdirectory_is_preserved_by_the_mapping(app: Application) -> laravel::Result<()> {
    let video = video_with_file("/storage/Videos/sub/dir/example.mp4").await?;

    app.get(format!("/videos/{}", video.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "files.0.url",
            "https://videos.example.com/~user/videos/sub/dir/example.mp4",
        );

    Ok(())
}

#[laravel::test]
async fn a_path_with_no_matching_prefix_has_no_url(app: Application) -> laravel::Result<()> {
    let video = video_with_file("/elsewhere/other.mp4").await?;

    // No fallback URL is rendered anywhere on the page.
    app.get(format!("/videos/{}", video.uuid))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("files.0.url", serde_json::Value::Null);

    Ok(())
}
