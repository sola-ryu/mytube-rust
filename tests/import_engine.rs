//! Engine tests: the full import path against Alan's real fixture data,
//! through the `TestSource` (same trait as yt-dlp).
//!
//! The Phase 1 success criterion lives here: a directory of real yt-dlp
//! output re-imports into a fresh database and produces the same archive
//! PHP's filesystem import would.

use std::fs;
use std::path::PathBuf;

use laravel::testing::prelude::*;

use app::config::mytube::MyTube;
use app::import::engine::{self, FilesystemOptions};
use app::import::source::SourceRegistry;
use app::models::{
    Channel, ImportError, ImportRunKind, Playlist, PlaylistItem, SourceType, Video, VideoFile, detect_youtube_url,
};
use serde_json::Value;

fn registry() -> SourceRegistry {
    SourceRegistry::default_with("yt-dlp".to_string(), PathBuf::from("tests/fixtures"))
}

async fn count_videos() -> u64 {
    Video::query().count().await.unwrap()
}

async fn find_video(source_type: SourceType, external_id: &str) -> Option<Video> {
    Video::query()
        .filter(Video::source_type.eq(source_type) & Video::external_id.eq(external_id))
        .first()
        .await
        .unwrap()
}

#[laravel::test]
async fn imports_a_real_fixture_video(app: Application) -> laravel::Result<()> {
    let _ = app;
    let outcome = engine::import_url(&registry(), "test://video/3U8utWFgIpA", true).await?;
    assert_eq!(outcome.items_imported, 1);
    assert_eq!(outcome.errors, 0);

    let video = find_video(SourceType::Youtube, "3U8utWFgIpA").await.unwrap();
    assert_eq!(video.title, "Alanaktion OS 11 Commercial");
    assert_eq!(video.duration, Some(16));
    assert_eq!(video.visibility, app::models::Visibility::Unlisted);
    assert!(!video.is_livestream);
    assert!(video.published_at.unwrap().to_string().starts_with("2009-11-11"));
    assert!(video.thumbnail_url.as_deref().is_some_and(|u| u.contains("ytimg.com")));
    // Raw JSON stored, stripped of the bulky re-derivable fields.
    let raw = video.metadata.as_ref().unwrap();
    assert_eq!(raw.get("id").and_then(Value::as_str), Some("3U8utWFgIpA"));
    assert!(raw.get("formats").is_none());
    assert!(raw.get("automatic_captions").is_none());

    // The channel came with it, upserted from the video JSON.
    let channel = Channel::query()
        .filter(Channel::source_type.eq(SourceType::Youtube) & Channel::external_id.eq("UCV06EjOa5Ns4P5G7XeGBn1w"))
        .first()
        .await?
        .unwrap();
    assert_eq!(channel.title, "Alan");
    assert_eq!(channel.custom_url.as_deref(), Some("alanaktion"));
    assert_eq!(video.channel_id, Some(channel.uuid));
    Ok(())
}

#[laravel::test]
async fn imports_the_second_real_fixture_video(app: Application) -> laravel::Result<()> {
    let _ = app;
    engine::import_url(&registry(), "test://video/hlB1eoX40fU", true).await?;
    let video = find_video(SourceType::Youtube, "hlB1eoX40fU").await.unwrap();
    assert_eq!(video.title, "Xusix OS 0.1.0.3 Test Video");
    assert_eq!(video.duration, Some(147));
    assert_eq!(video.visibility, app::models::Visibility::Unlisted);
    assert!(video.published_at.unwrap().to_string().starts_with("2010-08-03"));
    Ok(())
}

#[laravel::test]
async fn duplicate_import_is_idempotent(app: Application) -> laravel::Result<()> {
    let _ = app;
    let reg = registry();
    engine::import_url(&reg, "test://video/3U8utWFgIpA", true).await?;
    let first = find_video(SourceType::Youtube, "3U8utWFgIpA").await.unwrap();
    engine::import_url(&reg, "test://video/3U8utWFgIpA", true).await?;
    assert_eq!(count_videos().await, 1);
    let second = find_video(SourceType::Youtube, "3U8utWFgIpA").await.unwrap();
    assert_eq!(first.uuid, second.uuid, "re-import keeps the internal uuid");
    Ok(())
}

#[laravel::test]
async fn same_external_id_under_two_sources_is_two_videos(app: Application) -> laravel::Result<()> {
    let _ = app;
    let text =
        fs::read_to_string("tests/fixtures/2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json").unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    engine::import_video_json(SourceType::Youtube, &json).await?;
    engine::import_video_json(SourceType::Twitch, &json).await?;
    assert_eq!(count_videos().await, 2);
    let youtube = find_video(SourceType::Youtube, "3U8utWFgIpA").await.unwrap();
    let twitch = find_video(SourceType::Twitch, "3U8utWFgIpA").await.unwrap();
    assert_ne!(youtube.uuid, twitch.uuid);
    Ok(())
}

#[laravel::test]
async fn playlist_import_syncs_items(app: Application) -> laravel::Result<()> {
    let _ = app;
    let outcome = engine::import_playlist_url(&registry(), "test://playlist/PLalanaktion-test", true).await?;
    assert_eq!(outcome.items_imported, 3); // 1 playlist + 2 videos
    assert_eq!(outcome.errors, 0);

    let playlist = Playlist::query()
        .filter(Playlist::external_id.eq("PLalanaktion-test"))
        .first()
        .await?
        .unwrap();
    assert_eq!(playlist.title, "Alan's test playlist");
    assert_eq!(PlaylistItem::query().count().await?, 2);
    assert_eq!(count_videos().await, 2);

    // Re-import keeps item uuids and does not duplicate items.
    let before: Vec<_> = PlaylistItem::query()
        .filter(PlaylistItem::playlist_id.eq(playlist.uuid))
        .get()
        .await?
        .into_iter()
        .map(|item| item.uuid)
        .collect();
    engine::import_playlist_url(&registry(), "test://playlist/PLalanaktion-test", true).await?;
    assert_eq!(PlaylistItem::query().count().await?, 2);
    let after: Vec<_> = PlaylistItem::query()
        .filter(PlaylistItem::playlist_id.eq(playlist.uuid))
        .get()
        .await?
        .into_iter()
        .map(|item| item.uuid)
        .collect();
    assert_eq!(before, after, "re-import keeps item uuids");
    Ok(())
}

#[laravel::test]
async fn playlist_import_without_items_imports_metadata_only(app: Application) -> laravel::Result<()> {
    let _ = app;
    let outcome = engine::import_playlist_url(&registry(), "test://playlist/PLalanaktion-test", false).await?;
    assert_eq!(outcome.items_imported, 1);
    assert_eq!(PlaylistItem::query().count().await?, 0);
    assert_eq!(count_videos().await, 0);
    Ok(())
}

#[laravel::test]
async fn channel_import_imports_its_videos(app: Application) -> laravel::Result<()> {
    let _ = app;
    let outcome =
        engine::import_channel_url(&registry(), "test://channel/UCV06EjOa5Ns4P5G7XeGBn1w", true, false).await?;
    assert_eq!(outcome.items_imported, 3); // 1 channel + 2 videos
    assert_eq!(outcome.errors, 0);
    assert_eq!(count_videos().await, 2);
    Ok(())
}

#[laravel::test]
async fn channel_import_with_playlists_imports_them_too(app: Application) -> laravel::Result<()> {
    let _ = app;
    let outcome =
        engine::import_channel_url(&registry(), "test://channel/UCV06EjOa5Ns4P5G7XeGBn1w", true, true).await?;
    assert_eq!(outcome.items_imported, 6); // channel + 2 videos + playlist + 2 items
    assert_eq!(Playlist::query().count().await?, 1);
    assert_eq!(PlaylistItem::query().count().await?, 2);
    Ok(())
}

#[laravel::test]
async fn unknown_url_is_an_error(app: Application) -> laravel::Result<()> {
    let _ = app;
    let result = engine::import_url(&registry(), "https://example.com/watch?v=x", true).await;
    assert!(result.is_err());
    Ok(())
}

#[laravel::test]
async fn import_runs_track_success_and_failure(app: Application) -> laravel::Result<()> {
    let _ = app;
    let mut run = engine::start_run(
        ImportRunKind::Url,
        Some(SourceType::Youtube),
        "test://video/3U8utWFgIpA",
    )
    .await?;
    let outcome = engine::import_url(&registry(), "test://video/3U8utWFgIpA", true).await?;
    engine::finish_run(&mut run, &outcome).await?;
    assert_eq!(run.status, app::models::ImportRunStatus::Done);
    assert_eq!(run.items_imported, 1);

    let mut failed_run = engine::start_run(ImportRunKind::Url, None, "https://example.com/x").await?;
    let outcome = engine::ImportOutcome {
        items_imported: 0,
        errors: 1,
    };
    engine::finish_run(&mut failed_run, &outcome).await?;
    assert_eq!(failed_run.status, app::models::ImportRunStatus::Failed);
    assert!(failed_run.error.is_some());

    // Recorded errors are findable by (source, subject) and clear on success.
    engine::record_error(SourceType::Youtube, "test://video/nope", "boom").await?;
    let found = ImportError::query()
        .filter(ImportError::subject.eq("test://video/nope"))
        .first()
        .await?;
    assert!(found.is_some());
    engine::clear_error(SourceType::Youtube, "test://video/nope").await?;
    let found = ImportError::query()
        .filter(ImportError::subject.eq("test://video/nope"))
        .first()
        .await?;
    assert!(found.is_none());
    Ok(())
}

fn archive_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mytube-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // Alan's real archive files: video + sidecar JSON + thumbnail.
    for (video, sidecar, thumb) in [
        (
            "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].mp4",
            "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json",
            "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].jpg",
        ),
        (
            "2010-08-03 - Xusix OS 0.1.0.3 Test Video [hlB1eoX40fU].mp4",
            "2010-08-03 - Xusix OS 0.1.0.3 Test Video [hlB1eoX40fU].info.json",
            "2010-08-03 - Xusix OS 0.1.0.3 Test Video [hlB1eoX40fU].jpg",
        ),
    ] {
        fs::write(dir.join(video), "fake video bytes").unwrap();
        fs::copy(format!("tests/fixtures/{sidecar}"), dir.join(sidecar)).unwrap();
        fs::copy(format!("tests/fixtures/{thumb}"), dir.join(thumb)).unwrap();
    }
    dir
}

#[laravel::test]
async fn filesystem_import_reproduces_the_archive(app: Application) -> laravel::Result<()> {
    let config = app.config().section::<MyTube>();
    let dir = archive_dir("fs-import");
    let outcome = engine::import_filesystem(&dir, &FilesystemOptions::default(), config).await?;
    assert_eq!(outcome.items_imported, 2);
    assert_eq!(outcome.errors, 0);

    // Same archive PHP's filesystem import would produce: 2 videos,
    // 1 channel, 2 linked files.
    assert_eq!(count_videos().await, 2);
    assert_eq!(Channel::query().count().await?, 1);
    assert_eq!(VideoFile::query().count().await?, 2);

    let video = find_video(SourceType::Youtube, "3U8utWFgIpA").await.unwrap();
    assert_eq!(video.title, "Alanaktion OS 11 Commercial");
    assert_eq!(video.duration, Some(16));
    let file = VideoFile::query()
        .filter(VideoFile::video_id.eq(video.uuid))
        .first()
        .await?
        .unwrap();
    assert_eq!(file.mime_type, "video/mp4");
    assert_eq!(file.width, Some(1280));
    assert_eq!(file.height, Some(720));
    assert_eq!(file.duration, Some(16));
    // No prefix mapping in the test env, so the thumbnail stays the JSON URL.
    assert!(video.thumbnail_url.as_deref().is_some_and(|u| u.contains("ytimg.com")));

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn filesystem_import_without_a_sidecar_still_imports(app: Application) -> laravel::Result<()> {
    let config = app.config().section::<MyTube>();
    let dir = std::env::temp_dir().join(format!("mytube-test-fs-nosidecar-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("orphan [hlB1eoX40fU].mkv"), "fake video bytes").unwrap();

    let outcome = engine::import_filesystem(&dir, &FilesystemOptions::default(), config).await?;
    assert_eq!(outcome.items_imported, 1);
    let video = find_video(SourceType::Youtube, "hlB1eoX40fU").await.unwrap();
    assert_eq!(video.title, "hlB1eoX40fU"); // title falls back to the id
    assert!(video.channel_id.is_none());
    assert_eq!(VideoFile::query().count().await?, 1);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn filesystem_import_error_then_retry(app: Application) -> laravel::Result<()> {
    let config = app.config().section::<MyTube>();
    let dir = std::env::temp_dir().join(format!("mytube-test-fs-retry-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("bad [3U8utWFgIpA].mp4"), "fake video bytes").unwrap();
    fs::write(dir.join("bad [3U8utWFgIpA].info.json"), "{ this is not json").unwrap();

    // First run: the corrupt sidecar fails and is recorded.
    let outcome = engine::import_filesystem(&dir, &FilesystemOptions::default(), config).await?;
    assert_eq!(outcome.items_imported, 0);
    assert_eq!(outcome.errors, 1);
    assert_eq!(count_videos().await, 0);
    assert_eq!(ImportError::query().count().await?, 1);

    // Second run without --retry: the failed file is skipped.
    let outcome = engine::import_filesystem(&dir, &FilesystemOptions::default(), config).await?;
    assert_eq!(outcome.items_imported, 0);
    assert_eq!(outcome.errors, 0);

    // Fix the sidecar and retry: the video imports and the error clears.
    fs::copy(
        "tests/fixtures/2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json",
        dir.join("bad [3U8utWFgIpA].info.json"),
    )
    .unwrap();
    let options = FilesystemOptions {
        retry: true,
        ..Default::default()
    };
    let outcome = engine::import_filesystem(&dir, &options, config).await?;
    assert_eq!(outcome.items_imported, 1);
    assert_eq!(outcome.errors, 0);
    assert_eq!(ImportError::query().count().await?, 0);
    assert_eq!(count_videos().await, 1);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[test]
fn detects_youtube_urls() {
    use app::models::DetectedUrl;
    assert!(matches!(
        detect_youtube_url("https://www.youtube.com/watch?v=3U8utWFgIpA"),
        Some(DetectedUrl::Video(_))
    ));
    assert!(matches!(
        detect_youtube_url("https://youtu.be/3U8utWFgIpA"),
        Some(DetectedUrl::Video(_))
    ));
    assert!(matches!(
        detect_youtube_url("https://www.youtube.com/watch?v=3U8utWFgIpA&list=PLx"),
        Some(DetectedUrl::Video(_))
    ));
    assert!(matches!(
        detect_youtube_url("https://www.youtube.com/playlist?list=PLalanaktion-test"),
        Some(DetectedUrl::Playlist(_))
    ));
    assert!(matches!(
        detect_youtube_url("https://www.youtube.com/channel/UCV06EjOa5Ns4P5G7XeGBn1w"),
        Some(DetectedUrl::Channel(_))
    ));
    assert!(matches!(
        detect_youtube_url("https://www.youtube.com/@alanaktion"),
        Some(DetectedUrl::Channel(_))
    ));
    assert!(detect_youtube_url("https://example.com/watch?v=3U8utWFgIpA").is_none());
    assert!(detect_youtube_url("https://www.youtube.com/watch?v=short").is_none());
}
