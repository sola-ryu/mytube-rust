//! Pure metadata-derivation tests, against Alan's real yt-dlp sidecars.
//!
//! These need no database: they prove the derivation (and the stripping)
//! against the real archive data before the engine ever touches it.

use std::fs;

use app::import::metadata;
use app::models::{SourceType, Visibility};
use serde_json::Value;

const FIXTURE_2009: &str = "tests/fixtures/2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json";
const FIXTURE_2010: &str = "tests/fixtures/2010-08-03 - Xusix OS 0.1.0.3 Test Video [hlB1eoX40fU].info.json";

fn fixture(path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn parses_the_2009_real_fixture() {
    let json = fixture(FIXTURE_2009);
    let meta = metadata::parse_video(&json).unwrap();

    assert_eq!(meta.external_id, "3U8utWFgIpA");
    assert_eq!(meta.title, "Alanaktion OS 11 Commercial");
    assert_eq!(meta.channel_external_id.as_deref(), Some("UCV06EjOa5Ns4P5G7XeGBn1w"));
    assert_eq!(meta.channel_title.as_deref(), Some("Alan"));
    assert_eq!(meta.visibility, Visibility::Unlisted);
    assert!(!meta.is_livestream);
    assert_eq!(meta.duration, Some(16));
    assert_eq!(meta.width, Some(1280));
    assert_eq!(meta.height, Some(720));
    // 2009-11-11 11:14:13 UTC (timestamp 1257911653).
    let published = meta.published_at.unwrap().to_string();
    assert!(published.starts_with("2009-11-11"), "{published}");
    // The stored raw JSON is stripped, but the derived columns survive.
    assert!(metadata::is_stripped(&meta.raw));
    assert_eq!(meta.raw.get("id").and_then(Value::as_str), Some("3U8utWFgIpA"));
    assert_eq!(
        meta.raw.get("title").and_then(Value::as_str),
        Some("Alanaktion OS 11 Commercial")
    );
}

#[test]
fn parses_the_2010_real_fixture() {
    let json = fixture(FIXTURE_2010);
    let meta = metadata::parse_video(&json).unwrap();

    assert_eq!(meta.external_id, "hlB1eoX40fU");
    assert_eq!(meta.title, "Xusix OS 0.1.0.3 Test Video");
    assert_eq!(meta.channel_external_id.as_deref(), Some("UCV06EjOa5Ns4P5G7XeGBn1w"));
    assert_eq!(meta.visibility, Visibility::Unlisted);
    assert_eq!(meta.duration, Some(147));
    assert_eq!(meta.width, Some(400));
    assert_eq!(meta.height, Some(300));
    let published = meta.published_at.unwrap().to_string();
    assert!(published.starts_with("2010-08-03"), "{published}");
    assert!(metadata::is_stripped(&meta.raw));
}

#[test]
fn stripping_removes_formats_and_automatic_captions() {
    let mut json = serde_json::json!({
        "id": "3U8utWFgIpA",
        "title": "T",
        "formats": [{"format_id": "18", "url": "https://example.com/stale"}],
        "automatic_captions": {"en": [{"url": "https://example.com/cap"}]},
    });
    metadata::strip_metadata(&mut json);
    assert!(metadata::is_stripped(&json));
    assert_eq!(json.get("title").and_then(Value::as_str), Some("T"));

    // Both fixtures carry real `formats` lists (7 and 9 entries) that must
    // not survive into the stored metadata.
    for path in [FIXTURE_2009, FIXTURE_2010] {
        let json = fixture(path);
        assert!(json.get("formats").is_some(), "{path} should have formats to strip");
        let meta = metadata::parse_video(&json).unwrap();
        assert!(metadata::is_stripped(&meta.raw));
        assert!(meta.raw.get("formats").is_none());
        assert!(meta.raw.get("automatic_captions").is_none());
    }
}

#[test]
fn visibility_normalization_matches_php() {
    assert_eq!(metadata::normalize_visibility("private"), Visibility::Private);
    assert_eq!(metadata::normalize_visibility("unlisted"), Visibility::Unlisted);
    assert_eq!(metadata::normalize_visibility("public"), Visibility::Public);
    // Everything else is public, including yt-dlp's "subscriber_only".
    assert_eq!(metadata::normalize_visibility("subscriber_only"), Visibility::Public);
    assert_eq!(metadata::normalize_visibility(""), Visibility::Public);
}

#[test]
fn published_at_prefers_timestamp_then_upload_date() {
    let json = serde_json::json!({"timestamp": 1257911653, "upload_date": "20091111"});
    let ts = metadata::published_at_from_json(&json).unwrap();
    assert!(ts.to_string().starts_with("2009-11-11"));

    let json = serde_json::json!({"upload_date": "20100803"});
    let ts = metadata::published_at_from_json(&json).unwrap();
    assert_eq!(ts.to_string(), "2010-08-03T00:00:00Z");

    let json = serde_json::json!({"title": "no dates"});
    assert!(metadata::published_at_from_json(&json).is_none());
}

#[test]
fn thumbnail_prefers_top_level_then_widest() {
    let json = serde_json::json!({
        "thumbnail": "https://example.com/top.jpg",
        "thumbnails": [{"url": "https://example.com/wide.jpg", "width": 1920}],
    });
    assert_eq!(
        metadata::thumbnail_from_json(&json).as_deref(),
        Some("https://example.com/top.jpg")
    );

    let json = serde_json::json!({
        "thumbnails": [
            {"url": "https://example.com/small.jpg", "width": 120},
            {"url": "https://example.com/wide.jpg", "width": 1920},
            {"url": "https://example.com/mid.jpg", "width": 640},
        ],
    });
    assert_eq!(
        metadata::thumbnail_from_json(&json).as_deref(),
        Some("https://example.com/wide.jpg")
    );

    let json = serde_json::json!({"title": "no thumbs"});
    assert!(metadata::thumbnail_from_json(&json).is_none());
}

#[test]
fn channel_custom_url_from_uploader_id_then_channel_url() {
    let json = serde_json::json!({"id": "UCx", "uploader_id": "@alanaktion"});
    assert_eq!(metadata::custom_url_from_json(&json).as_deref(), Some("alanaktion"));
    let json = serde_json::json!({"id": "UCx", "channel_url": "https://www.youtube.com/channel/UCx"});
    assert_eq!(metadata::custom_url_from_json(&json).as_deref(), Some("UCx"));
    let json = serde_json::json!({"id": "UCx"});
    assert!(metadata::custom_url_from_json(&json).is_none());
}

#[test]
fn parse_video_requires_an_id() {
    let json = serde_json::json!({"title": "no id"});
    assert!(metadata::parse_video(&json).is_err());
}

#[test]
fn canonicalize_id_is_identity_for_youtube() {
    assert_eq!(
        metadata::canonicalize_id(SourceType::Youtube, "3U8utWFgIpA"),
        "3U8utWFgIpA"
    );
}

/// Phase 5, Twitch (first other source): the real VOD JSON captured live
/// 2026-12-03 (`twitch.tv/videos/2946364783`, shroud). A Twitch VOD names
/// no `channel_id` — the channel is the uploader login, derived by the
/// engine from `uploader_id`, not by this parser.
#[test]
fn parses_a_real_twitch_vod() {
    let json = fixture("tests/fixtures/twitch-vod-v2946364783.json");
    let meta = metadata::parse_video(&json).unwrap();

    assert_eq!(meta.external_id, "v2946364783");
    assert_eq!(meta.title, "100% CHAPTER 3 WILL BE FINISHED.");
    assert_eq!(meta.channel_external_id, None);
    assert_eq!(meta.channel_title.as_deref(), Some("shroud"));
    assert_eq!(meta.visibility, Visibility::Public);
    assert!(!meta.is_livestream);
    assert_eq!(meta.duration, Some(19098));
    assert!(metadata::is_stripped(&meta.raw));
}

/// The channel object yt-dlp returns for `twitch.tv/<login>/videos`:
/// `id` is the login, and the title is the listing's, not the channel's.
#[test]
fn parses_a_twitch_channel_videos_listing() {
    let json = fixture("tests/fixtures/twitch-channel-shroud.json");
    let meta = metadata::parse_channel(&json).unwrap();

    assert_eq!(meta.external_id, "shroud");
    assert_eq!(meta.title, "shroud");
    assert_eq!(meta.custom_url.as_deref(), Some("shroud"));
}
