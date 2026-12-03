//! The yt-dlp source: the only real source in v1, YouTube-only.
//!
//! Thin subprocess wrapper. Every fetch is one `yt-dlp` invocation with
//! `--dump-json` / `--dump-single-json` and `--skip-download`; the engine
//! does the parsing. Verified patterns (Phase 0, spike A–C):
//! - video metadata: `--dump-single-json --skip-download --no-warnings`
//! - channel/playlist metadata: `--dump-single-json --skip-download
//!   --flat-playlist --playlist-end 1`
//! - flat enumeration: `--dump-json --skip-download --flat-playlist`
//!   (one JSON object per line; the first line is a video entry, not a
//!   playlist object)
//! - Twitch needs `--socket-timeout 60`; that timeout is passed on every
//!   fetch. yt-dlp's own socket timeout is separate from the process
//!   timeout below.
//!
//! `yt-dlp --version` is the boot check: a missing or failing binary is
//! reported, not panicked on.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use laravel::process::{Process, ProcessTimedOut};
use serde_json::Value;

use crate::import::source::{PlaylistFetch, Source, SourceError};
use crate::models::{DetectedUrl, SourceType};

/// Default per-fetch process timeout (seconds). Enumeration of a huge
/// channel can take minutes; single fetches are normally fast.
const FETCH_TIMEOUT_SECS: u64 = 120;
const ENUMERATE_TIMEOUT_SECS: u64 = 600;

/// yt-dlp's own network socket timeout, passed on every fetch.
const SOCKET_TIMEOUT: &str = "60";

/// The yt-dlp implementation of [`Source`]. One instance per source type
/// the registry serves (YouTube, Twitch): the same binary and fetch
/// shapes, but each instance only detects its own platform's URLs.
pub struct YtDlpSource {
    bin: String,
    source_type: SourceType,
}

impl YtDlpSource {
    pub fn new(bin: impl Into<String>) -> Self {
        Self::for_source(bin, SourceType::Youtube)
    }

    /// Build for a source type: the registry looks sources up by type, so
    /// each platform gets its own instance of the same binary.
    pub fn for_source(bin: impl Into<String>, source_type: SourceType) -> Self {
        Self {
            bin: bin.into(),
            source_type,
        }
    }

    /// A Twitch channel URL always resolves to its videos listing for
    /// metadata fetches: a bare `twitch.tv/<login>` returns the live
    /// stream object while the channel is live, while `<login>/videos`
    /// returns the channel's videos playlist in both states. The run's
    /// subject keeps the URL the operator gave; only the fetch is
    /// normalized.
    fn twitch_channel_url(url: &str) -> String {
        let trimmed = url.trim_end_matches('/');
        if trimmed.to_ascii_lowercase().ends_with("/videos") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/videos")
        }
    }

    /// `yt-dlp --version`, or `None` when the binary is missing/failing.
    pub async fn version(&self) -> Option<String> {
        let result = Process::new([self.bin.clone(), "--version".to_string()])
            .run()
            .await
            .ok()?;
        if !result.successful() {
            return None;
        }
        let version = result.output().trim().to_string();
        (!version.is_empty()).then_some(version)
    }

    /// Run yt-dlp and return stdout, or a [`SourceError`].
    ///
    /// Runs through `laravel::process::Process`, not a raw tokio spawn,
    /// so tests can fake yt-dlp with `process::fake` (the download path
    /// already did; the fetch path did not, which left
    /// `import:refresh-playlists` untestable).
    async fn run(&self, args: &[&str], timeout: Duration) -> Result<Vec<u8>, SourceError> {
        let mut command: Vec<String> = vec![self.bin.clone()];
        command.extend(args.iter().map(|arg| arg.to_string()));
        let result = match Process::new(command).timeout(timeout).run().await {
            Ok(result) => result,
            Err(e) => {
                if e.downcast_ref::<ProcessTimedOut>().is_some() {
                    return Err(SourceError::Timeout(timeout.as_secs()));
                }
                if let Some(io) = e.downcast_ref::<std::io::Error>() {
                    if io.kind() == std::io::ErrorKind::NotFound {
                        return Err(SourceError::BinaryMissing(self.bin.clone()));
                    }
                    return Err(SourceError::Io(std::io::Error::new(io.kind(), io.to_string())));
                }
                return Err(SourceError::Io(std::io::Error::other(e.to_string())));
            }
        };
        if !result.successful() {
            return Err(SourceError::CommandFailed {
                code: result.exit_code().unwrap_or(-1),
                stderr: truncate_stderr(result.error_output_bytes()),
            });
        }
        Ok(result.output_bytes().to_vec())
    }

    /// One yt-dlp invocation returning a single JSON object on stdout.
    async fn run_single_json(&self, args: &[&str]) -> Result<Value, SourceError> {
        let stdout = self.run(args, Duration::from_secs(FETCH_TIMEOUT_SECS)).await?;
        let text = String::from_utf8_lossy(&stdout);
        serde_json::from_str(text.trim()).map_err(|e| SourceError::InvalidJson(e.to_string()))
    }

    /// One yt-dlp invocation returning one JSON object per stdout line.
    async fn run_json_lines(&self, args: &[&str]) -> Result<Vec<Value>, SourceError> {
        let stdout = self.run(args, Duration::from_secs(ENUMERATE_TIMEOUT_SECS)).await?;
        let text = String::from_utf8_lossy(&stdout);
        let mut entries = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_str(line).map_err(|e| SourceError::InvalidJson(e.to_string()))?;
            entries.push(value);
        }
        Ok(entries)
    }

    /// Base args for a metadata fetch: quiet, no download, generous socket timeout.
    fn base_args() -> Vec<&'static str> {
        vec!["--no-warnings", "--socket-timeout", SOCKET_TIMEOUT, "--skip-download"]
    }
}

impl Source for YtDlpSource {
    fn source_type(&self) -> SourceType {
        self.source_type
    }

    fn display_name(&self) -> &'static str {
        match self.source_type {
            SourceType::Youtube => "YouTube (yt-dlp)",
            SourceType::Twitch => "Twitch (yt-dlp)",
            _ => "yt-dlp",
        }
    }

    fn detect(&self, url: &str) -> Option<DetectedUrl> {
        match self.source_type {
            SourceType::Youtube => crate::models::detect_youtube_url(url),
            SourceType::Twitch => crate::models::detect_twitch_url(url),
            _ => None,
        }
    }

    fn fetch_video(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Value, SourceError>> + Send + '_>> {
        let url = url.to_string();
        Box::pin(async move {
            let mut args = Self::base_args();
            args.push("--dump-single-json");
            args.push(&url);
            self.run_single_json(&args).await
        })
    }

    fn fetch_channel(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Value, SourceError>> + Send + '_>> {
        let url = url.to_string();
        let is_twitch = self.source_type == SourceType::Twitch;
        Box::pin(async move {
            // Twitch channel metadata comes from the videos listing (see
            // `twitch_channel_url`); YouTube fetches the URL as given.
            let url = if is_twitch { Self::twitch_channel_url(&url) } else { url };
            let mut args = Self::base_args();
            args.extend(["--dump-single-json", "--flat-playlist", "--playlist-end", "1"]);
            args.push(&url);
            self.run_single_json(&args).await
        })
    }

    fn fetch_playlist(
        &self,
        url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<PlaylistFetch, SourceError>> + Send + '_>> {
        let url = url.to_string();
        Box::pin(async move {
            let mut args = Self::base_args();
            args.extend(["--dump-single-json", "--flat-playlist", "--playlist-end", "1"]);
            args.push(&url);
            let meta = self.run_single_json(&args).await?;

            let mut entry_args = Self::base_args();
            entry_args.extend(["--dump-json", "--flat-playlist"]);
            entry_args.push(&url);
            let entries = self.run_json_lines(&entry_args).await?;

            Ok((meta, entries))
        })
    }

    fn enumerate(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Vec<Value>, SourceError>> + Send + '_>> {
        let url = url.to_string();
        let is_twitch = self.source_type == SourceType::Twitch;
        Box::pin(async move {
            // A Twitch channel import enumerates the channel URL itself
            // (no uploads-playlist id exists, unlike YouTube's UU
            // playlist) — and a bare channel URL enumerates the live
            // stream while live, so normalize to the videos listing.
            let url = if is_twitch
                && crate::models::detect_twitch_url(&url).is_some_and(|d| matches!(d, DetectedUrl::Channel(_)))
            {
                Self::twitch_channel_url(&url)
            } else {
                url
            };
            let mut args = Self::base_args();
            args.extend(["--dump-json", "--flat-playlist"]);
            args.push(&url);
            self.run_json_lines(&args).await
        })
    }
}

/// The uploads-playlist id for a channel id (`UU` + channel id minus `UC`).
pub fn uploads_playlist_id(channel_id: &str) -> Option<String> {
    channel_id.strip_prefix("UC").map(|rest| format!("UU{rest}"))
}

/// First 2 KB of stderr, single line — enough to diagnose a failed fetch
/// without flooding the import error.
fn truncate_stderr(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let first = text.lines().next().unwrap_or("").trim();
    const MAX: usize = 2048;
    if first.len() > MAX {
        format!("{}…", &first[..MAX])
    } else {
        first.to_string()
    }
}
