//! Filesystem scanning tests: filename matching, sidecar discovery, globs.
//!
//! Pure tests (no database). The scan runs against a throwaway temp dir
//! shaped like a real yt-dlp archive, including Alan's real fixture
//! filenames.

use std::fs;
use std::path::{Path, PathBuf};

use app::import::filesystem::{self, VIDEO_EXTENSIONS};
use app::models::SourceType;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mytube-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, contents: &str) {
    fs::write(dir.join(name), contents).unwrap();
}

const VIDEO_JSON: &str = r#"{"id": "3U8utWFgIpA", "title": "Alanaktion OS 11 Commercial", "channel_id": "UCV06EjOa5Ns4P5G7XeGBn1w", "channel": "Alan", "duration": 16, "availability": "unlisted", "timestamp": 1257911653, "formats": [], "automatic_captions": {}}"#;

#[test]
fn matches_youtube_filenames() {
    assert_eq!(
        filesystem::match_filename("Alanaktion OS 11 Commercial [3U8utWFgIpA].mp4", SourceType::Youtube).as_deref(),
        Some("3U8utWFgIpA")
    );
    assert_eq!(
        filesystem::match_filename("video-3U8utWFgIpA.mp4", SourceType::Youtube).as_deref(),
        Some("3U8utWFgIpA")
    );
    // Too short, too long, or no id at all: no match.
    assert!(filesystem::match_filename("video.mp4", SourceType::Youtube).is_none());
    assert!(filesystem::match_filename("video-short.mp4", SourceType::Youtube).is_none());
    assert!(filesystem::match_filename("video-3U8utWFgIpAtoolong.mp4", SourceType::Youtube).is_none());
    // Non-video extensions never match, even with an id.
    assert!(filesystem::match_filename("video [3U8utWFgIpA].jpg", SourceType::Youtube).is_none());
    // Other sources have no filename pattern yet.
    assert!(filesystem::match_filename("video [3U8utWFgIpA].mp4", SourceType::Twitter).is_none());
}

#[test]
fn matches_twitch_filenames() {
    assert_eq!(
        filesystem::match_filename(
            "2026-12-01 - 100% CHAPTER 3 WILL BE FINISHED. [v2946364783].mp4",
            SourceType::Twitch
        )
        .as_deref(),
        Some("v2946364783")
    );
    assert_eq!(
        filesystem::match_filename("video-v2946364783.mp4", SourceType::Twitch).as_deref(),
        Some("v2946364783")
    );
    // No `v` prefix, too short, or a YouTube id: no match.
    assert!(filesystem::match_filename("video [2946364783].mp4", SourceType::Twitch).is_none());
    assert!(filesystem::match_filename("video [v123].mp4", SourceType::Twitch).is_none());
    assert!(filesystem::match_filename("video [3U8utWFgIpA].mp4", SourceType::Twitch).is_none());
}

#[test]
fn scan_finds_videos_and_sidecars() {
    let dir = temp_dir("scan");
    write(
        &dir,
        "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].mp4",
        "fake video",
    );
    write(
        &dir,
        "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json",
        VIDEO_JSON,
    );
    write(
        &dir,
        "2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].jpg",
        "fake thumb",
    );
    // A video with no sidecar at all.
    write(&dir, "orphan [hlB1eoX40fU].mkv", "fake video");
    // Not a video: ignored. No id: ignored.
    write(&dir, "notes.txt", "x");
    write(&dir, "no-id-here.mp4", "fake video");

    let found = filesystem::scan_directory(&dir, &[], None);
    assert_eq!(found.len(), 2);

    let with_sidecar = found.iter().find(|f| f.external_id == "3U8utWFgIpA").unwrap();
    assert_eq!(with_sidecar.source_type, SourceType::Youtube);
    assert!(with_sidecar.info_json.is_some());
    assert!(with_sidecar.thumbnail.is_some());

    let orphan = found.iter().find(|f| f.external_id == "hlB1eoX40fU").unwrap();
    assert!(orphan.info_json.is_none());
    assert!(orphan.thumbnail.is_none());

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn scan_is_recursive_and_excludes_globs() {
    let dir = temp_dir("recursive");
    let sub = dir.join("sub");
    fs::create_dir_all(&sub).unwrap();
    write(&dir, "top [3U8utWFgIpA].mp4", "fake");
    write(&sub, "nested [hlB1eoX40fU].mp4", "fake");
    write(&dir, "skipme [3U8utWFgIpA].mp4", "fake");

    let found = filesystem::scan_directory(&dir, &["skipme".to_string()], None);
    assert_eq!(found.len(), 2);

    // A bare exclude pattern matches anywhere in the path.
    assert!(filesystem::matches_glob("skipme", "/tmp/x/skipme [id].mp4"));
    assert!(filesystem::matches_glob("*.mp4", "/tmp/x/video.mp4"));
    assert!(!filesystem::matches_glob("*.mp4", "/tmp/x/video.mkv"));
    assert!(filesystem::matches_glob("/tmp/*/video.mp4", "/tmp/abc/video.mp4"));

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sidecar_discovery_prefers_the_direct_forms() {
    let dir = temp_dir("sidecar");
    // `<file>.info.json` wins over the basename-swapped form.
    write(&dir, "v [3U8utWFgIpA].mp4", "fake");
    write(&dir, "v [3U8utWFgIpA].mp4.info.json", VIDEO_JSON);
    write(&dir, "v [3U8utWFgIpA].info.json", "{}");
    let found = filesystem::find_sidecar_info_json(&dir.join("v [3U8utWFgIpA].mp4"), "3U8utWFgIpA").unwrap();
    assert_eq!(found.file_name().unwrap(), "v [3U8utWFgIpA].mp4.info.json");

    // Basename-swapped form when the direct one is absent.
    fs::remove_file(dir.join("v [3U8utWFgIpA].mp4.info.json")).unwrap();
    let found = filesystem::find_sidecar_info_json(&dir.join("v [3U8utWFgIpA].mp4"), "3U8utWFgIpA").unwrap();
    assert_eq!(found.file_name().unwrap(), "v [3U8utWFgIpA].info.json");

    // Any same-dir `.info.json` containing the id.
    fs::remove_file(dir.join("v [3U8utWFgIpA].info.json")).unwrap();
    write(&dir, "other [3U8utWFgIpA].info.json", VIDEO_JSON);
    let found = filesystem::find_sidecar_info_json(&dir.join("v [3U8utWFgIpA].mp4"), "3U8utWFgIpA").unwrap();
    assert_eq!(found.file_name().unwrap(), "other [3U8utWFgIpA].info.json");

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn video_extensions_are_the_php_set() {
    assert_eq!(VIDEO_EXTENSIONS, ["mp4", "m4v", "avi", "mkv", "webm"]);
}
