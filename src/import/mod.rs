//! Import: the yt-dlp import engine (Phase 1).
//!
//! - [`metadata`] derives model columns from yt-dlp JSON (and strips
//!   `automatic_captions` / `formats` before the raw JSON is stored).
//! - [`source`] is the plugin interface; [`ytdlp`] is the only real
//!   implementation in v1, [`test_source`] replays fixture JSON.
//! - [`filesystem`] walks a directory of yt-dlp output.
//! - [`ffprobe`] is the best-effort dimension/duration fallback.
//! - [`engine`] is the only path from source JSON to the database.
//! - [`downloader`] runs yt-dlp to fetch a video's file (Phase 2).
//! - [`thumbs`] generates thumbnails/posters with ffmpeg.

pub mod downloader;
pub mod engine;
pub mod ffprobe;
pub mod filesystem;
pub mod metadata;
pub mod source;
pub mod test_source;
pub mod thumbs;
pub mod ytdlp;

use std::path::PathBuf;

use crate::config::mytube::MyTube;
use crate::import::source::SourceRegistry;

/// Build the registry the engine and the commands share, from config.
///
/// The yt-dlp binary comes from `YTDL_PATH`; the test source reads
/// fixtures from `MYTUBE_TEST_FIXTURES_DIR`, defaulting to
/// `tests/fixtures` under the working directory.
pub fn registry(config: &MyTube) -> SourceRegistry {
    let fixtures_dir = std::env::var("MYTUBE_TEST_FIXTURES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("tests/fixtures"));
    SourceRegistry::default_with(config.ytdl_path.clone(), fixtures_dir)
}
