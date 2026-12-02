//! The test source: replays fixture JSON through the same [`Source`] trait
//! the real yt-dlp source implements. `test://` URLs only, so it is
//! harmless in production — and it proves a second source plugs in without
//! touching the engine.
//!
//! URL shapes (the `<id>` is the external id):
//! - `test://video/<id>` — `<id>.info.json` in the fixtures dir (matches
//!   `[<id>].info.json` filenames too, like Alan's real archive files)
//! - `test://channel/<id>` — `channel-<id>.json`
//! - `test://playlist/<id>` — `playlist-<id>.json` (metadata + `entries`)
//!
//! Enumerating a channel returns every `*.info.json` video fixture in the
//! dir; enumerating a playlist returns that playlist's `entries`.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use serde_json::Value;

use crate::import::source::{PlaylistFetch, Source, SourceError};
use crate::models::{DetectedUrl, SourceType};

/// Replays fixture JSON files as a source.
pub struct TestSource {
    fixtures_dir: PathBuf,
}

impl TestSource {
    pub fn new(fixtures_dir: impl Into<PathBuf>) -> Self {
        Self {
            fixtures_dir: fixtures_dir.into(),
        }
    }

    fn video_path(&self, id: &str) -> Option<PathBuf> {
        let dir = self.fixtures_dir.as_path();
        // Exact name first, then the `[id]` archive naming.
        let exact = dir.join(format!("{id}.info.json"));
        if exact.is_file() {
            return Some(exact);
        }
        let needle = format!("[{id}]");
        let entries = std::fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".info.json") && name.contains(&needle) {
                return Some(entry.path());
            }
        }
        None
    }

    fn read_json(&self, path: &PathBuf) -> Result<Value, SourceError> {
        let text = std::fs::read_to_string(path)?;
        serde_json::from_str(&text).map_err(|e| SourceError::InvalidJson(e.to_string()))
    }

    fn video_fixture(&self, id: &str) -> Result<Value, SourceError> {
        match self.video_path(id) {
            Some(path) => self.read_json(&path),
            None => Err(SourceError::FixtureNotFound(format!(
                "no fixture for video {id} in {}",
                self.fixtures_dir.display()
            ))),
        }
    }

    fn all_video_fixtures(&self) -> Result<Vec<Value>, SourceError> {
        let mut videos = Vec::new();
        let entries = std::fs::read_dir(&self.fixtures_dir)?;
        let mut names: Vec<String> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".info.json") && !n.starts_with("channel-") && !n.starts_with("playlist-"))
            .collect();
        names.sort();
        for name in names {
            videos.push(self.read_json(&self.fixtures_dir.join(name))?);
        }
        Ok(videos)
    }

    /// Flat entries for a channel's playlists: one per `playlist-*.json`
    /// fixture, with the `test://` URL the engine imports it by.
    fn channel_playlist_entries(&self, _channel_id: &str) -> Result<Vec<Value>, SourceError> {
        let entries = std::fs::read_dir(&self.fixtures_dir)?;
        let mut names: Vec<String> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("playlist-") && n.ends_with(".json"))
            .collect();
        names.sort();
        let mut out = Vec::new();
        for name in names {
            let meta = self.read_json(&self.fixtures_dir.join(&name))?;
            let id = meta.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            let mut entry = serde_json::Map::new();
            entry.insert("id".into(), Value::String(id.clone()));
            entry.insert("url".into(), Value::String(format!("test://playlist/{id}")));
            if let Some(title) = meta.get("title") {
                entry.insert("title".into(), title.clone());
            }
            out.push(Value::Object(entry));
        }
        Ok(out)
    }
}

impl Source for TestSource {
    fn source_type(&self) -> SourceType {
        SourceType::Youtube
    }

    fn display_name(&self) -> &'static str {
        "Test fixtures (test://)"
    }

    fn detect(&self, url: &str) -> Option<DetectedUrl> {
        let rest = url.strip_prefix("test://")?;
        let (kind, id) = rest.split_once('/')?;
        if id.is_empty() {
            return None;
        }
        match kind {
            "video" => Some(DetectedUrl::Video(url.to_string())),
            "playlist" => Some(DetectedUrl::Playlist(url.to_string())),
            "channel" => Some(DetectedUrl::Channel(url.to_string())),
            _ => None,
        }
    }

    fn fetch_video(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Value, SourceError>> + Send + '_>> {
        let id = url.strip_prefix("test://video/").unwrap_or("").to_string();
        Box::pin(async move { self.video_fixture(&id) })
    }

    fn fetch_channel(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Value, SourceError>> + Send + '_>> {
        let id = url.strip_prefix("test://channel/").unwrap_or("").to_string();
        Box::pin(async move {
            let path = self.fixtures_dir.join(format!("channel-{id}.json"));
            if !path.is_file() {
                return Err(SourceError::FixtureNotFound(format!(
                    "no fixture for channel {id} in {}",
                    self.fixtures_dir.display()
                )));
            }
            self.read_json(&path)
        })
    }

    fn fetch_playlist(
        &self,
        url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<PlaylistFetch, SourceError>> + Send + '_>> {
        let id = url.strip_prefix("test://playlist/").unwrap_or("").to_string();
        Box::pin(async move {
            let path = self.fixtures_dir.join(format!("playlist-{id}.json"));
            if !path.is_file() {
                return Err(SourceError::FixtureNotFound(format!(
                    "no fixture for playlist {id} in {}",
                    self.fixtures_dir.display()
                )));
            }
            let meta = self.read_json(&path)?;
            let entries = meta
                .get("entries")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            Ok((meta, entries))
        })
    }

    fn enumerate(&self, url: &str) -> Pin<Box<dyn Future<Output = Result<Vec<Value>, SourceError>> + Send + '_>> {
        let url = url.to_string();
        Box::pin(async move {
            if let Some(id) = url.strip_prefix("test://playlist/") {
                let path = self.fixtures_dir.join(format!("playlist-{id}.json"));
                if !path.is_file() {
                    return Err(SourceError::FixtureNotFound(format!(
                        "no fixture for playlist {id} in {}",
                        self.fixtures_dir.display()
                    )));
                }
                let meta = self.read_json(&path)?;
                let entries = meta
                    .get("entries")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                return Ok(entries);
            }
            if let Some(rest) = url.strip_prefix("test://channel/") {
                // `test://channel/<id>/playlists`: the channel's playlists,
                // as flat entries shaped like yt-dlp's (`id` + `url`).
                if let Some(id) = rest.strip_suffix("/playlists") {
                    return self.channel_playlist_entries(id);
                }
                return self.all_video_fixtures();
            }
            // A YouTube uploads playlist (`UU...`) enumerates the channel's
            // videos — the engine derives it from the channel id.
            if url.contains("youtube.com/playlist?list=UU") {
                return self.all_video_fixtures();
            }
            Err(SourceError::UnsupportedUrl(url))
        })
    }
}
