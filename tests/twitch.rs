//! Twitch (Phase 5): the first source beyond YouTube, served by the same
//! yt-dlp binary through a second registry instance.
//!
//! Live fetch verified 2026-12-03 against public Twitch content in the
//! sandbox (shroud's channel + VODs). Fixtures are that real yt-dlp
//! output, saved under `tests/fixtures/twitch-*`.

use std::fs;

use laravel::process;
use laravel::testing::prelude::*;

use app::import::engine;
use app::import::metadata;
use app::models::{Channel, DetectedUrl, SourceType, Video, detect_twitch_url, twitch_video_id};
use serde_json::Value;

const VOD_FIXTURE: &str = "tests/fixtures/twitch-vod-v2946364783.json";
const CHANNEL_FIXTURE: &str = "tests/fixtures/twitch-channel-shroud.json";
const CHANNEL_VIDEOS_FIXTURE: &str = "tests/fixtures/twitch-channel-videos.jsonl";

fn fixture(path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn fixture_lines(path: &str) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

async fn find_video(external_id: &str) -> Option<Video> {
    Video::query()
        .filter(Video::source_type.eq(SourceType::Twitch) & Video::external_id.eq(external_id))
        .first()
        .await
        .unwrap()
}

async fn find_channel(external_id: &str) -> Option<Channel> {
    Channel::query()
        .filter(Channel::source_type.eq(SourceType::Twitch) & Channel::external_id.eq(external_id))
        .first()
        .await
        .unwrap()
}

// ---------------------------------------------------------------------------
// URL detection (pure)
// ---------------------------------------------------------------------------

#[test]
fn detects_twitch_video_channel_and_listing_urls() {
    assert!(matches!(
        detect_twitch_url("https://www.twitch.tv/videos/2946364783"),
        Some(DetectedUrl::Video(_))
    ));
    assert!(matches!(
        detect_twitch_url("https://twitch.tv/shroud"),
        Some(DetectedUrl::Channel(_))
    ));
    assert!(matches!(
        detect_twitch_url("https://www.twitch.tv/shroud/videos"),
        Some(DetectedUrl::Channel(_))
    ));
    // Not Twitch, not a video, not a channel page.
    assert!(detect_twitch_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").is_none());
    assert!(detect_twitch_url("https://www.twitch.tv/directory").is_none());
    assert!(detect_twitch_url("https://clips.twitch.tv/AbC123").is_none());
    // Collections are not detected in v1 (no live collection to verify).
    assert!(detect_twitch_url("https://www.twitch.tv/collections/AbC12345678901").is_none());
}

#[test]
fn twitch_video_id_canonicalizes_with_the_v_prefix() {
    assert_eq!(
        twitch_video_id("https://www.twitch.tv/videos/2946364783").as_deref(),
        Some("v2946364783")
    );
    assert!(twitch_video_id("https://www.twitch.tv/shroud").is_none());
}

// ---------------------------------------------------------------------------
// Engine: video + channel linking from real yt-dlp JSON
// ---------------------------------------------------------------------------

#[laravel::test]
async fn imports_a_twitch_vod_with_its_channel(app: Application) -> laravel::Result<()> {
    let _ = app;
    let json = fixture(VOD_FIXTURE);
    let video = engine::import_video_json(SourceType::Twitch, &json).await?;

    assert_eq!(video.external_id, "v2946364783");
    assert_eq!(video.title, "100% CHAPTER 3 WILL BE FINISHED.");
    assert_eq!(video.duration, Some(19098));
    assert!(!video.is_livestream);
    // The VOD names no channel id — the channel is the uploader login.
    let channel = find_channel("shroud").await.unwrap();
    assert_eq!(channel.title, "shroud");
    assert_eq!(channel.custom_url.as_deref(), Some("shroud"));
    assert_eq!(video.channel_id, Some(channel.uuid));
    Ok(())
}

#[laravel::test]
async fn imports_a_flat_channel_listing_entry_with_its_channel(app: Application) -> laravel::Result<()> {
    let _ = app;
    let entries = fixture_lines(CHANNEL_VIDEOS_FIXTURE);
    assert_eq!(entries.len(), 2);
    // Flat entries name no channel id or uploader — only the listing's
    // `playlist_id` (the login) links them to the channel.
    let video = engine::import_video_json(SourceType::Twitch, &entries[0]).await?;
    assert_eq!(video.external_id, "v2948219250");
    let channel = find_channel("shroud").await.unwrap();
    assert_eq!(video.channel_id, Some(channel.uuid));
    Ok(())
}

#[laravel::test]
async fn imports_a_twitch_channel_from_its_videos_listing(app: Application) -> laravel::Result<()> {
    let _ = app;
    let json = fixture(CHANNEL_FIXTURE);
    let channel = engine::import_channel_json(SourceType::Twitch, &json).await?;

    assert_eq!(channel.external_id, "shroud");
    assert_eq!(channel.title, "shroud");
    assert_eq!(channel.custom_url.as_deref(), Some("shroud"));
    // The listing's own metadata is stored, stripped like YouTube's.
    assert!(metadata::is_stripped(channel.metadata.as_ref().unwrap()));
    Ok(())
}

// ---------------------------------------------------------------------------
// End to end: the real registry, yt-dlp faked with the real fixtures
// ---------------------------------------------------------------------------

#[laravel::test]
async fn imports_a_twitch_vod_url_end_to_end(app: Application) -> laravel::Result<()> {
    let vod = fs::read_to_string(VOD_FIXTURE).unwrap();
    let _processes = process::fake()
        .with("yt-dlp *--dump-single-json*", vod)
        .prevent_stray_processes();

    app.command("import:url https://www.twitch.tv/videos/2946364783")
        .await
        .assert_successful();

    let video = find_video("v2946364783").await.unwrap();
    assert_eq!(video.title, "100% CHAPTER 3 WILL BE FINISHED.");
    let channel = find_channel("shroud").await.unwrap();
    assert_eq!(video.channel_id, Some(channel.uuid));
    Ok(())
}

#[laravel::test]
async fn imports_a_twitch_channel_with_videos_end_to_end(app: Application) -> laravel::Result<()> {
    let meta = fs::read_to_string(CHANNEL_FIXTURE).unwrap();
    let lines: Vec<String> = fixture_lines(CHANNEL_VIDEOS_FIXTURE)
        .iter()
        .map(|entry| serde_json::to_string(entry).unwrap())
        .collect();
    let _processes = process::fake()
        .with("yt-dlp *--dump-single-json*", meta)
        .with("yt-dlp *--dump-json*", lines.join("\n"))
        .prevent_stray_processes();

    app.command("import:channel-url https://www.twitch.tv/shroud")
        .await
        .assert_successful();

    let channel = find_channel("shroud").await.unwrap();
    assert_eq!(channel.title, "shroud");
    assert_eq!(Video::query().count().await?, 2);
    for id in ["v2948219250", "v2946364783"] {
        let video = find_video(id).await.unwrap();
        assert_eq!(video.channel_id, Some(channel.uuid));
    }
    Ok(())
}
