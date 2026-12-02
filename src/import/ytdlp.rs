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
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;

use crate::import::source::{PlaylistFetch, Source, SourceError};
use crate::models::{DetectedUrl, SourceType};

/// Default per-fetch process timeout (seconds). Enumeration of a huge
/// channel can take minutes; single fetches are normally fast.
const FETCH_TIMEOUT_SECS: u64 = 120;
const ENUMERATE_TIMEOUT_SECS: u64 = 600;

/// yt-dlp's own network socket timeout, passed on every fetch.
const SOCKET_TIMEOUT: &str = "60";

/// The yt-dlp implementation of [`Source`], YouTube-only in v1.
pub struct YtDlpSource {
    bin: String,
}

impl YtDlpSource {
    pub fn new(bin: impl Into<String>) -> Self {
        Self { bin: bin.into() }
    }

    /// `yt-dlp --version`, or `None` when the binary is missing/failing.
    pub async fn version(&self) -> Option<String> {
        let output = Command::new(&self.bin)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        String::from_utf8(output.stdout)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Run yt-dlp and return stdout, or a [`SourceError`].
    async fn run(&self, args: &[&str], timeout: Duration) -> Result<Vec<u8>, SourceError> {
        let child = match Command::new(&self.bin)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
        {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(SourceError::BinaryMissing(self.bin.clone()));
            }
            Err(e) => return Err(SourceError::Io(e)),
        };
        let output = match tokio::time::timeout(timeout, child.wait_with_output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(e)) => return Err(SourceError::Io(e)),
            Err(_) => return Err(SourceError::Timeout(timeout.as_secs())),
        };
        if !output.status.success() {
            return Err(SourceError::CommandFailed {
                code: output.status.code().unwrap_or(-1),
                stderr: truncate_stderr(&output.stderr),
            });
        }
        Ok(output.stdout)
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
        SourceType::Youtube
    }

    fn display_name(&self) -> &'static str {
        "YouTube (yt-dlp)"
    }

    fn detect(&self, url: &str) -> Option<DetectedUrl> {
        crate::models::detect_youtube_url(url)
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
        Box::pin(async move {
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
        Box::pin(async move {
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
