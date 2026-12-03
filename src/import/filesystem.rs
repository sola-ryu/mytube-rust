//! Filesystem import: walk a directory, match video files by their
//! `[id]` (or `-id`) suffix, and find the yt-dlp sidecars that go with them.
//!
//! Mirrors PHP's `ImportFilesystem` + `YouTube::matchFilename`:
//! - video extensions: mp4, m4v, avi, mkv, webm
//! - id patterns: `-<id>.ext` or ` [<id>].ext`, id = 11 chars `[A-Za-z0-9_-]`
//! - sidecar `.info.json`: `<file>.info.json`, basename-swapped
//!   `.info.json`, or any same-dir `.info.json` containing the id
//! - sidecar image: jpg/jpeg/png/webp, `<file>.<ext>` or basename-swapped,
//!   or a same-dir image containing the id
//! - exclude patterns are PHP-style globs (`*` matches anything, a bare
//!   pattern is wrapped as `*pattern*`)

use std::path::{Path, PathBuf};

use crate::models::SourceType;

/// Video extensions the scanner recognizes.
pub const VIDEO_EXTENSIONS: [&str; 5] = ["mp4", "m4v", "avi", "mkv", "webm"];

/// Image extensions a sidecar thumbnail may have.
pub const IMAGE_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// One video file found by the scan, with its sidecars (if any).
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub source_type: SourceType,
    pub external_id: String,
    pub info_json: Option<PathBuf>,
    pub thumbnail: Option<PathBuf>,
}

/// Walk `dir` recursively and return every video file with a recognized
/// `[id]` in its name, skipping excluded paths. `source_filter` limits
/// the scan to one source's filename pattern (v1: YouTube only).
pub fn scan_directory(dir: &Path, exclude: &[String], source_filter: Option<SourceType>) -> Vec<ScannedFile> {
    let mut found = Vec::new();
    scan_dir_recursive(dir, exclude, source_filter, &mut found);
    found
}

fn scan_dir_recursive(dir: &Path, exclude: &[String], source_filter: Option<SourceType>, found: &mut Vec<ScannedFile>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let path_str = path.to_string_lossy();
        if exclude.iter().any(|pattern| matches_glob(pattern, &path_str)) {
            continue;
        }
        let file_type = entry.file_type().ok();
        if file_type.is_some_and(|t| t.is_dir()) {
            scan_dir_recursive(&path, exclude, source_filter, found);
            continue;
        }
        let source_type = source_filter.unwrap_or(SourceType::Youtube);
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !VIDEO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(external_id) = match_filename(filename, source_type) {
            found.push(ScannedFile {
                info_json: find_sidecar_info_json(&path, &external_id),
                thumbnail: find_sidecar_image(&path, &external_id),
                path,
                source_type,
                external_id,
            });
        }
    }
}

/// Extract a video id from a filename for a source. YouTube: `-<id>.ext`
/// or ` [<id>].ext` with an 11-char id, mirroring PHP's regex
/// `-([A-Za-z0-9_\-]{11})\.(mp4|m4v|avi|mkv|webm)$` and its bracket form.
pub fn match_filename(filename: &str, source_type: SourceType) -> Option<String> {
    match source_type {
        SourceType::Youtube => match_youtube_filename(filename),
        SourceType::Twitch => match_twitch_filename(filename),
        _ => None,
    }
}

/// Twitch VOD ids are `v` + 9-10 digits (PHP's `v?\d{9,10}` in
/// `TwitchVideo::matchFilename`): `-v<digits>.ext` or ` [v<digits>].ext`.
fn match_twitch_filename(filename: &str) -> Option<String> {
    let (stem, ext) = filename.rsplit_once('.')?;
    if !VIDEO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
        return None;
    }
    if let Some(bracketed) = stem.strip_suffix(']')
        && let Some((_, id)) = bracketed.rsplit_once('[')
        && is_twitch_video_id(id)
    {
        return Some(id.to_string());
    }
    if let Some((_, id)) = stem.rsplit_once('-')
        && is_twitch_video_id(id)
    {
        return Some(id.to_string());
    }
    None
}

fn is_twitch_video_id(id: &str) -> bool {
    let Some(digits) = id.strip_prefix('v') else {
        return false;
    };
    (9..=10).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
}

fn match_youtube_filename(filename: &str) -> Option<String> {
    // Only video files: the extension must be one of the video extensions.
    let (stem, ext) = filename.rsplit_once('.')?;
    if !VIDEO_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
        return None;
    }
    // ` [ID]` form.
    if let Some(bracketed) = stem.strip_suffix(']')
        && let Some((_, id)) = bracketed.rsplit_once('[')
        && is_video_id(id)
    {
        return Some(id.to_string());
    }
    // `-ID` form: the id is the last `-`-separated segment.
    if let Some((_, id)) = stem.rsplit_once('-')
        && is_video_id(id)
    {
        return Some(id.to_string());
    }
    None
}

fn is_video_id(id: &str) -> bool {
    id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Find the sidecar `.info.json` for a video file, PHP's
/// `findSidecarInfoJsonFile` order: `<file>.info.json`, basename-swapped
/// `.info.json`, then any same-dir `.info.json` containing the id.
pub fn find_sidecar_info_json(video_path: &Path, external_id: &str) -> Option<PathBuf> {
    // `<file>.info.json`
    let with_suffix = {
        let mut p = video_path.as_os_str().to_os_string();
        p.push(".info.json");
        PathBuf::from(p)
    };
    if with_suffix.is_file() {
        return Some(with_suffix);
    }
    // basename-swapped: replace the video extension with `.info.json`.
    let swapped = video_path.with_extension("info.json");
    if swapped.is_file() {
        return Some(swapped);
    }
    // Any same-dir `.info.json` whose name contains the id.
    let dir = video_path.parent()?;
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".info.json") && name.contains(external_id) {
            return Some(entry.path());
        }
    }
    None
}

/// Find the sidecar thumbnail image for a video file: `<file>.<ext>`,
/// basename-swapped, then any same-dir image containing the id.
pub fn find_sidecar_image(video_path: &Path, external_id: &str) -> Option<PathBuf> {
    for ext in IMAGE_EXTENSIONS {
        let with_suffix = {
            let mut p = video_path.as_os_str().to_os_string();
            p.push(".");
            p.push(ext);
            PathBuf::from(p)
        };
        if with_suffix.is_file() {
            return Some(with_suffix);
        }
        let swapped = video_path.with_extension(ext);
        if swapped.is_file() {
            return Some(swapped);
        }
    }
    let dir = video_path.parent()?;
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_image = IMAGE_EXTENSIONS
            .iter()
            .any(|ext| name.to_ascii_lowercase().ends_with(&format!(".{ext}")));
        if is_image && name.contains(external_id) {
            return Some(entry.path());
        }
    }
    None
}

/// PHP-style glob: `*` matches any sequence (including `/`), `?` matches
/// one char. A pattern with no `*` or `?` is wrapped as `*pattern*`,
/// matching PHP's exclude handling.
pub fn matches_glob(pattern: &str, text: &str) -> bool {
    let effective = if pattern.contains('*') || pattern.contains('?') {
        pattern.to_string()
    } else {
        format!("*{pattern}*")
    };
    glob_match(effective.as_bytes(), text.as_bytes())
}

fn glob_match(pattern: &[u8], text: &[u8]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }
    match pattern[0] {
        b'*' => {
            // Collapse consecutive `*`, then try every split.
            let mut p = 1;
            while p < pattern.len() && pattern[p] == b'*' {
                p += 1;
            }
            for i in 0..=text.len() {
                if glob_match(&pattern[p..], &text[i..]) {
                    return true;
                }
            }
            false
        }
        b'?' => !text.is_empty() && glob_match(&pattern[1..], &text[1..]),
        c => !text.is_empty() && text[0] == c && glob_match(&pattern[1..], &text[1..]),
    }
}
