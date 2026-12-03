//! Maintenance commands (Phase 4): `import:delete-missing`,
//! `import:delete-duplicates`, `import:metadata`, `import:thumbnails`,
//! and the generalized `import:refresh-playlists` — every command run
//! against re-imported data, including Alan's real fixture files.

use std::fs;
use std::path::PathBuf;

use laravel::model::{create, update};
use laravel::process;
use laravel::testing::prelude::*;

use app::models::{Channel, ImportError, ImportRun, ImportRunStatus, Playlist, Video, VideoFile};

const FIXTURE_NAME: &str = "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA]";

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mytube-test-maint-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The fixture video imported from the test source (metadata only).
async fn fixture_video(app: &Application) -> laravel::Result<Video> {
    app.command("import:url test://video/3U8utWFgIpA")
        .await
        .assert_successful();
    Ok(Video::query()
        .filter(Video::external_id.eq("3U8utWFgIpA"))
        .first()
        .await?
        .unwrap())
}

/// Place the fixture video file + sidecar + thumbnail in `dir`, as
/// yt-dlp output would look.
fn place_fixture_files(dir: &std::path::Path) {
    fs::write(dir.join(format!("{FIXTURE_NAME}.mp4")), "fake video bytes").unwrap();
    fs::copy(
        format!("tests/fixtures/{FIXTURE_NAME}.info.json"),
        dir.join(format!("{FIXTURE_NAME}.info.json")),
    )
    .unwrap();
    fs::copy(
        format!("tests/fixtures/{FIXTURE_NAME}.jpg"),
        dir.join(format!("{FIXTURE_NAME}.jpg")),
    )
    .unwrap();
}

#[laravel::test]
async fn delete_missing_removes_rows_for_files_not_on_disk(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("missing");
    let real_path = dir.join("real.mp4");
    fs::write(&real_path, "fake video bytes").unwrap();
    create!(VideoFile {
        video: &video,
        path: real_path.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
    })
    .await?;
    create!(VideoFile {
        video: &video,
        path: dir.join("gone.mp4").to_string_lossy().into_owned(),
        mime_type: "video/mp4",
    })
    .await?;

    app.command("import:delete-missing")
        .await
        .assert_successful()
        .assert_output_contains("1 records deleted.");
    assert_eq!(VideoFile::query().count().await?, 1);
    assert!(real_path.is_file());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn delete_duplicates_keeps_the_matching_file(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("dupes");
    let mp4_path = dir.join("video.mp4");
    let webm_path = dir.join("video.webm");
    fs::write(&mp4_path, "fake mp4 bytes").unwrap();
    fs::write(&webm_path, "fake webm bytes").unwrap();
    create!(VideoFile {
        video: &video,
        path: mp4_path.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
    })
    .await?;
    create!(VideoFile {
        video: &video,
        path: webm_path.to_string_lossy().into_owned(),
        mime_type: "video/webm",
    })
    .await?;

    app.command("import:delete-duplicates --mime-type video/mp4 --force")
        .await
        .assert_successful();
    assert_eq!(VideoFile::query().count().await?, 1);
    let remaining = VideoFile::query().first().await?.unwrap();
    assert_eq!(remaining.mime_type, "video/mp4");
    assert!(mp4_path.is_file());
    assert!(!webm_path.exists());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn delete_duplicates_without_options_keeps_everything(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("dupes-keep");
    let mp4_path = dir.join("video.mp4");
    let webm_path = dir.join("video.webm");
    fs::write(&mp4_path, "fake mp4 bytes").unwrap();
    fs::write(&webm_path, "fake webm bytes").unwrap();
    create!(VideoFile {
        video: &video,
        path: mp4_path.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
    })
    .await?;
    create!(VideoFile {
        video: &video,
        path: webm_path.to_string_lossy().into_owned(),
        mime_type: "video/webm",
    })
    .await?;

    // No --mime-type/--resolution: the default keeps every file, so even
    // --force deletes nothing.
    app.command("import:delete-duplicates --force")
        .await
        .assert_successful();
    assert_eq!(VideoFile::query().count().await?, 2);
    assert!(mp4_path.is_file());
    assert!(webm_path.is_file());

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn metadata_backfills_size_from_disk(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("meta");
    let path = dir.join("video.mp4");
    fs::write(&path, "fake video bytes").unwrap();
    let file = create!(VideoFile {
        video: &video,
        path: path.to_string_lossy().into_owned(),
        mime_type: "video/mp4",
        size: None,
        width: None,
        height: None,
        duration: None,
    })
    .await?;

    app.command("import:metadata --no-ffprobe")
        .await
        .assert_successful()
        .assert_output_contains("Updated metadata for 1 files.");
    let file = VideoFile::query()
        .filter(VideoFile::id.eq(file.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(file.size, Some(16));
    // ffprobe was skipped, so dimensions stay missing.
    assert_eq!(file.width, None);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn metadata_warns_and_skips_files_not_on_disk(app: Application) -> laravel::Result<()> {
    let video = fixture_video(&app).await?;
    let dir = test_dir("meta-gone");
    let file = create!(VideoFile {
        video: &video,
        path: dir.join("gone.mp4").to_string_lossy().into_owned(),
        mime_type: "video/mp4",
        size: None,
    })
    .await?;

    app.command("import:metadata")
        .await
        .assert_successful()
        .assert_output_contains("Updated metadata for 0 files.");
    let file = VideoFile::query()
        .filter(VideoFile::id.eq(file.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(file.size, None);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

fn thumb_dir() -> PathBuf {
    std::env::temp_dir().join("mytube-test-thumbs")
}

fn app_with_thumb_prefix() -> Application {
    let dir = thumb_dir();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    app::testing::configure()
        .with_envs([
            ("VIDEO_FILE_FILESYSTEM_PREFIXES", dir.to_str().unwrap()),
            ("VIDEO_FILE_URL_PREFIXES", "https://videos.example.com/~user/videos/"),
        ])
        .create()
}

#[laravel::test(app = app_with_thumb_prefix)]
async fn thumbnails_backfills_from_the_sidecar_image(app: Application) -> laravel::Result<()> {
    let dir = thumb_dir();
    place_fixture_files(&dir);
    app.command(&format!("import:filesystem {}", dir.display()))
        .await
        .assert_successful();

    // The filesystem import already set the thumbnail from the sidecar;
    // clear it to prove the backfill restores it.
    let video = Video::query().first().await?.unwrap();
    assert!(video.thumbnail_url.is_some());
    let mut video = video.clone();
    let cleared: Option<String> = None;
    update!(video {
        thumbnail_url: cleared.clone(),
        poster_url: cleared,
    })
    .await?;

    app.command("import:thumbnails")
        .await
        .assert_successful()
        .assert_output_contains("Updated thumbnails for 1 videos.");
    let video = Video::query().first().await?.unwrap();
    assert_eq!(
        video.thumbnail_url.as_deref(),
        Some("https://videos.example.com/~user/videos/2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].jpg")
    );
    assert_eq!(video.poster_url, video.thumbnail_url);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn refresh_playlists_reimports_a_test_playlist(app: Application) -> laravel::Result<()> {
    app.command("import:playlist-url test://playlist/PLalanaktion-test")
        .await
        .assert_successful();
    assert_eq!(Playlist::query().count().await?, 1);
    assert_eq!(Video::query().count().await?, 2);

    // The refresh re-imports through the playlist's public URL, so the
    // YouTube source runs yt-dlp: fake both of its calls from the same
    // fixture the test source replays — the single JSON for the playlist
    // meta, then one JSON object per line for its entries.
    let fixture = fs::read_to_string("tests/fixtures/playlist-PLalanaktion-test.json").unwrap();
    let value: serde_json::Value = serde_json::from_str(&fixture).unwrap();
    let lines: Vec<String> = value["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| serde_json::to_string(entry).unwrap())
        .collect();
    let _processes = process::fake()
        .with("yt-dlp *--dump-single-json*", fixture)
        .with("yt-dlp *--dump-json*", lines.join("\n"))
        .prevent_stray_processes();

    app.command("import:refresh-playlists")
        .await
        .assert_successful()
        .assert_output_contains("Refreshed 1 playlists.");
    assert_eq!(Playlist::query().count().await?, 1);
    assert_eq!(Video::query().count().await?, 2);
    let run = ImportRun::query()
        .filter(ImportRun::kind.eq(app::models::ImportRunKind::Playlist))
        .latest(ImportRun::id)
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);

    Ok(())
}

#[laravel::test]
async fn refresh_playlists_records_failures_and_exits_1(app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;
    create!(Playlist {
        channel: &channel,
        external_id: "PLdoesnotexist123456",
        title: "Broken Playlist",
        description: "A playlist yt-dlp cannot fetch.",
    })
    .await?;
    let _processes = process::fake().with("yt-dlp *", "").prevent_stray_processes();

    app.command("import:refresh-playlists").await.assert_exit_code(1);
    assert_eq!(ImportError::query().count().await?, 1);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Failed);

    Ok(())
}
