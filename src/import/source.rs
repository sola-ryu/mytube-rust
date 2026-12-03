//! The `Source` trait: the plugin interface between the import engine and
//! any video source. The engine only knows this trait, so a second source
//! plugs in without touching the engine.
//!
//! v1 ships three implementations: [`YtDlpSource`] twice — once per
//! platform it serves (YouTube, Twitch) — and [`TestSource`] (replays
//! fixture JSON through the same trait, for tests and for proving the
//! interface works).

use std::path::PathBuf;

use serde_json::Value;
use thiserror::Error;

use crate::models::{DetectedUrl, SourceType};

/// What a source fetch can fail with.
#[derive(Debug, Error)]
pub enum SourceError {
    #[error("source binary not found: {0}")]
    BinaryMissing(String),
    #[error("source binary failed (exit {code}): {stderr}")]
    CommandFailed { code: i32, stderr: String },
    #[error("source binary timed out after {0} seconds")]
    Timeout(u64),
    #[error("invalid JSON from source: {0}")]
    InvalidJson(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("fixture not found: {0}")]
    FixtureNotFound(String),
    #[error("unsupported url for this source: {0}")]
    UnsupportedUrl(String),
}

/// The result of fetching a playlist: its metadata object, plus the flat
/// entries (one JSON object per video, enough to upsert video rows without
/// a second fetch per video).
pub type PlaylistFetch = (Value, Vec<Value>);

use std::future::Future;
use std::pin::Pin;

/// A video source: fetch metadata, enumerate a channel or playlist, and
/// (Phase 2) resolve a download URL. All metadata arrives as raw yt-dlp
/// shaped JSON; the engine derives columns from it.
///
/// Async methods return boxed futures (rather than `async_trait`) so the
/// trait stays object-safe for `Box<dyn Source>`.
pub trait Source: Send + Sync {
    fn source_type(&self) -> SourceType;
    fn display_name(&self) -> &'static str;

    /// Recognize a URL this source can import, or `None`.
    fn detect(&self, url: &str) -> Option<DetectedUrl>;

    /// Fetch one video's full metadata JSON.
    fn fetch_video(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Value, SourceError>> + Send + '_>>;

    /// Fetch one channel's metadata JSON.
    fn fetch_channel(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Value, SourceError>> + Send + '_>>;

    /// Fetch one playlist's metadata JSON plus its flat entries.
    fn fetch_playlist(
        &self,
        url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<PlaylistFetch, SourceError>> + Send + '_>>;

    /// Flat-enumerate a channel or playlist URL: one JSON object per video.
    fn enumerate(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Vec<Value>, SourceError>> + Send + '_>>;
}

/// The registry the engine and the commands share: every source the app
/// knows about, in priority order for URL detection.
pub struct SourceRegistry {
    sources: Vec<Box<dyn Source>>,
}

impl SourceRegistry {
    pub fn new(sources: Vec<Box<dyn Source>>) -> Self {
        Self { sources }
    }

    /// Build the default registry: yt-dlp (real) plus the test source
    /// (fixture replay). The test source only answers `test://` URLs, so it
    /// is harmless in production. yt-dlp serves two platforms from one
    /// binary, one registry instance per type.
    pub fn default_with(ytdl_path: String, fixtures_dir: PathBuf) -> Self {
        Self::new(vec![
            Box::new(crate::import::ytdlp::YtDlpSource::for_source(
                ytdl_path.clone(),
                SourceType::Youtube,
            )),
            Box::new(crate::import::ytdlp::YtDlpSource::for_source(
                ytdl_path,
                SourceType::Twitch,
            )),
            Box::new(crate::import::test_source::TestSource::new(fixtures_dir)),
        ])
    }

    /// First source that recognizes the URL, plus what it detected.
    pub fn detect(&self, url: &str) -> Option<(&dyn Source, DetectedUrl)> {
        self.sources
            .iter()
            .find_map(|source| source.detect(url).map(|detected| (source.as_ref(), detected)))
    }

    /// The source for a type, or `None` when no implementation exists.
    pub fn source(&self, source_type: SourceType) -> Option<&dyn Source> {
        self.sources
            .iter()
            .find(|s| s.source_type() == source_type)
            .map(|s| s.as_ref())
    }

    /// Every registered source, for `import:sources`.
    pub fn list(&self) -> Vec<(SourceType, &'static str)> {
        self.sources
            .iter()
            .map(|s| (s.source_type(), s.display_name()))
            .collect()
    }
}
