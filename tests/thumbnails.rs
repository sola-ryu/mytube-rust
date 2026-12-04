//! `generate:thumbs` (follow-up after Phase 5): real ffmpeg thumbnail +
//! poster generation from a real file, skip behaviour, uuid filtering,
//! the missing-ffmpeg error, the ffprobe fallback, and delete unlinking
//! a generated thumbnail via its `/thumbs/` URL.
//!
//! The command writes into `storage/app/thumbs/generated/` (gitignored,
//! like the dev DB); each test removes the files it generated.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::import::thumbs;
use app::models::{Role, User, Video, VideoFile};

/// One test's corner of the temp dir (unique per test so parallel tests
/// never share a file).
fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mytube-test-thumbs-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn app() -> Application {
    app::testing::configure().create()
}

/// A real mp4: ffmpeg `testsrc`, `duration` seconds, 640x360.
fn make_mp4(dir: &Path, name: &str, duration: u64) -> PathBuf {
    let out = dir.join(name);
    let status = StdCommand::new("ffmpeg")
        .args([
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc=duration={duration}:size=640x360:rate=10"),
            "-pix_fmt",
            "yuv420p",
            "-y",
            out.to_str().unwrap(),
        ])
        .output()
        .expect("ffmpeg must be present for thumbnail tests");
    assert!(
        status.status.success(),
        "ffmpeg testsrc failed: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    out
}

/// The `width,height` of an image file, via ffprobe.
fn image_dimensions(path: &Path) -> (u32, u32) {
    let output = StdCommand::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0",
            path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "ffprobe failed on {}", path.display());
    let text = String::from_utf8_lossy(&output.stdout);
    let (width, height) = text.trim().split_once(',').unwrap();
    (width.parse().unwrap(), height.parse().unwrap())
}

/// A video with one local file whose stored duration is `duration`
/// seconds — the seek position (30%) stays inside the clip.
async fn video_with_clip(mp4: &Path, duration: i64) -> laravel::Result<(Video, VideoFile)> {
    let video = Video::factory().create().await?;
    let file = create!(VideoFile {
        video: &video,
        path: mp4.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
        duration: Some(duration),
    })
    .await?;
    Ok((video, file))
}

fn generated_paths(video: &Video) -> (PathBuf, PathBuf) {
    (
        PathBuf::from(format!("storage/app/thumbs/generated/{}@360p.jpg", video.uuid)),
        PathBuf::from(format!("storage/app/thumbs/generated/{}@720p.jpg", video.uuid)),
    )
}

fn remove_generated(video: &Video) {
    let (thumb, poster) = generated_paths(video);
    let _ = fs::remove_file(thumb);
    let _ = fs::remove_file(poster);
}

#[laravel::test(app = app)]
async fn generates_real_thumbnails_from_a_real_file(app: Application) -> laravel::Result<()> {
    let dir = test_dir("real");
    let mp4 = make_mp4(&dir, "clip.mp4", 10);
    let (video, _) = video_with_clip(&mp4, 10).await.unwrap();

    app.command("generate:thumbs")
        .await
        .assert_successful()
        .assert_output_contains("Generated thumbnails for 1 videos.");

    let (thumb, poster) = generated_paths(&video);
    assert!(thumb.is_file(), "thumbnail was not written");
    assert!(poster.is_file(), "poster was not written");
    // JPEG magic, and the right sizes (scale + black pad, PHP's fit).
    assert_eq!(&fs::read(&thumb).unwrap()[..3], &[0xFF, 0xD8, 0xFF]);
    assert_eq!(image_dimensions(&thumb), (480, 360));
    assert_eq!(image_dimensions(&poster), (1280, 720));

    let video = Video::query().first().await.unwrap().unwrap();
    assert_eq!(
        video.thumbnail_url.as_deref(),
        Some(format!("/thumbs/generated/{}@360p.jpg", video.uuid).as_str())
    );
    assert_eq!(
        video.poster_url.as_deref(),
        Some(format!("/thumbs/generated/{}@720p.jpg", video.uuid).as_str())
    );
    remove_generated(&video);
    Ok(())
}

#[laravel::test(app = app)]
async fn skips_a_video_with_both_urls(app: Application) -> laravel::Result<()> {
    let dir = test_dir("skip-both");
    let mp4 = make_mp4(&dir, "clip.mp4", 10);
    let video = create!(Video::factory() {
        thumbnail_url: Some("https://i.ytimg.com/vi/x/hqdefault.jpg".to_string()),
        poster_url: Some("https://i.ytimg.com/vi/x/maxresdefault.jpg".to_string()),
    })
    .await
    .unwrap();
    create!(VideoFile {
        video: &video,
        path: mp4.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
        duration: Some(10),
    })
    .await
    .unwrap();

    app.command("generate:thumbs")
        .await
        .assert_successful()
        .assert_output_contains("No videos missing thumbnails with files available.");

    let (thumb, poster) = generated_paths(&video);
    assert!(!thumb.exists(), "thumbnail should not have been generated");
    assert!(!poster.exists(), "poster should not have been generated");
    let video = Video::query().first().await.unwrap().unwrap();
    assert_eq!(
        video.thumbnail_url.as_deref(),
        Some("https://i.ytimg.com/vi/x/hqdefault.jpg")
    );
    assert_eq!(
        video.poster_url.as_deref(),
        Some("https://i.ytimg.com/vi/x/maxresdefault.jpg")
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn skips_a_video_with_no_files(app: Application) -> laravel::Result<()> {
    Video::factory().create().await.unwrap();

    app.command("generate:thumbs")
        .await
        .assert_successful()
        .assert_output_contains("No videos missing thumbnails with files available.");
    Ok(())
}

#[laravel::test(app = app)]
async fn uuid_filter_limits_generation(app: Application) -> laravel::Result<()> {
    let dir = test_dir("uuid-filter");
    let mp4 = make_mp4(&dir, "clip.mp4", 10);
    // `video_files.path` is unique, so the second video needs its own copy.
    let mp4_second = dir.join("clip-second.mp4");
    fs::copy(&mp4, &mp4_second).unwrap();
    let (first, _) = video_with_clip(&mp4, 10).await.unwrap();
    let (second, _) = video_with_clip(&mp4_second, 10).await.unwrap();

    app.command(&format!("generate:thumbs {}", first.uuid))
        .await
        .assert_successful()
        .assert_output_contains("Generated thumbnails for 1 videos.");

    let first = Video::query()
        .filter(Video::uuid.eq(first.uuid))
        .first()
        .await
        .unwrap()
        .unwrap();
    let second = Video::query()
        .filter(Video::uuid.eq(second.uuid))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert!(
        first.thumbnail_url.is_some(),
        "filtered-in video should have a thumbnail"
    );
    assert!(first.poster_url.is_some(), "filtered-in video should have a poster");
    assert!(second.thumbnail_url.is_none(), "filtered-out video must stay missing");
    assert!(second.poster_url.is_none(), "filtered-out video must stay missing");
    remove_generated(&first);
    Ok(())
}

#[laravel::test(app = app)]
async fn missing_ffmpeg_reports_clearly(_app: Application) -> laravel::Result<()> {
    let dir = test_dir("no-ffmpeg");
    let mp4 = make_mp4(&dir, "clip.mp4", 10);
    let (video, file) = video_with_clip(&mp4, 10).await.unwrap();
    let out_dir = test_dir("no-ffmpeg-out");

    let err = thumbs::generate(&video, &file, &out_dir, "definitely-not-ffmpeg", "ffprobe")
        .await
        .unwrap_err();
    assert!(
        matches!(err, thumbs::ThumbError::BinaryMissing(_)),
        "expected BinaryMissing, got {err}"
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn unknown_duration_falls_back_to_10s_without_ffprobe(_app: Application) -> laravel::Result<()> {
    let dir = test_dir("no-ffprobe");
    // 30s clip: the 10s fallback seek is safely inside it.
    let mp4 = make_mp4(&dir, "clip.mp4", 30);
    let video = create!(Video::factory() { duration: None }).await.unwrap();
    let file = create!(VideoFile {
        video: &video,
        path: mp4.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
        duration: None,
    })
    .await
    .unwrap();
    let out_dir = test_dir("no-ffprobe-out");

    let outcome = thumbs::generate(&video, &file, &out_dir, "ffmpeg", "definitely-not-ffprobe")
        .await
        .unwrap();
    assert!(outcome.thumbnail && outcome.poster, "both sizes should generate");
    assert_eq!(
        image_dimensions(&out_dir.join(format!("{}@360p.jpg", video.uuid))),
        (480, 360)
    );
    assert_eq!(
        image_dimensions(&out_dir.join(format!("{}@720p.jpg", video.uuid))),
        (1280, 720)
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn delete_unlinks_a_generated_thumbnail(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory() { role: Role::Admin }).await.unwrap();
    let mut video = Video::factory().create().await.unwrap();
    let (thumb, _) = generated_paths(&video);
    fs::create_dir_all(thumb.parent().unwrap()).unwrap();
    fs::write(&thumb, b"fake jpeg").unwrap();
    update!(video {
        thumbnail_url: Some(format!("/thumbs/generated/{}@360p.jpg", video.uuid)),
    })
    .await
    .unwrap();

    // The video's thumbnail is the generated file; deleting with the
    // files flag must unlink it (the /thumbs/ URL maps back to storage).
    app.delete(format!("/videos/{}?files=1", video.uuid))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/videos");

    assert!(!thumb.exists(), "generated thumbnail should have been unlinked");
    assert!(Video::query().first().await.unwrap().is_none());
    Ok(())
}
