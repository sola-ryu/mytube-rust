use laravel::prelude::*;
use serde::{Deserialize, Serialize};

/// The platform a video, channel, or playlist comes from. External ids are
/// only unique *within* their source — a YouTube id and a Twitch id may
/// collide — so identity is always `(SourceType, external_id)` plus the
/// internal `uuid`, never a bare external id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Youtube,
    Twitch,
    Twitter,
    Floatplane,
}

impl SourceType {
    pub fn display_name(self) -> &'static str {
        match self {
            SourceType::Youtube => "YouTube",
            SourceType::Twitch => "Twitch",
            SourceType::Twitter => "Twitter",
            SourceType::Floatplane => "Floatplane",
        }
    }

    /// Parse a source type from its stored name (`"youtube"`, ...).
    pub fn from_name(name: &str) -> Option<SourceType> {
        match name {
            "youtube" => Some(SourceType::Youtube),
            "twitch" => Some(SourceType::Twitch),
            "twitter" => Some(SourceType::Twitter),
            "floatplane" => Some(SourceType::Floatplane),
            _ => None,
        }
    }

    /// Public URL of a video on its source platform, mirroring the PHP
    /// `Source` implementations. Unknown types have no link.
    pub fn video_link(self, external_id: &str, channel_custom_url: Option<&str>) -> Option<String> {
        match self {
            SourceType::Youtube => Some(format!("https://www.youtube.com/watch?v={external_id}")),
            SourceType::Twitch => Some(format!(
                "https://www.twitch.tv/videos/{}",
                external_id.trim_start_matches('v')
            )),
            SourceType::Twitter => {
                channel_custom_url.map(|custom_url| format!("https://twitter.com/{custom_url}/status/{external_id}"))
            }
            SourceType::Floatplane => Some(format!("https://www.floatplane.com/post/{external_id}")),
        }
    }

    /// Public URL of a channel on its source platform.
    pub fn channel_link(self, external_id: &str, custom_url: Option<&str>, username: Option<&str>) -> Option<String> {
        match self {
            SourceType::Youtube => Some(match username {
                Some(username) => format!("https://www.youtube.com/@{username}"),
                None => format!("https://www.youtube.com/channel/{external_id}"),
            }),
            SourceType::Twitch => custom_url.map(|custom_url| format!("https://www.twitch.tv/{custom_url}")),
            SourceType::Twitter => custom_url.map(|custom_url| format!("https://twitter.com/{custom_url}")),
            SourceType::Floatplane => {
                custom_url.map(|custom_url| format!("https://www.floatplane.com/channel/{custom_url}"))
            }
        }
    }
}

/// What a source recognized a URL as. Carries the original URL: the engine
/// passes it back to the source's `fetch_*` method.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetectedUrl {
    Video(String),
    Playlist(String),
    Channel(String),
}

impl DetectedUrl {
    pub fn url(&self) -> &str {
        match self {
            DetectedUrl::Video(url) | DetectedUrl::Playlist(url) | DetectedUrl::Channel(url) => url,
        }
    }
}

/// Recognize a YouTube URL, mirroring PHP's `YouTube::matchUrl` plus the
/// channel/playlist URL shapes the engine needs.
///
/// - video: `youtube.com/watch?v=<id>`, `youtu.be/<id>`,
///   `youtube.com/shorts/<id>`, `youtube.com/embed/<id>`
/// - playlist: `youtube.com/playlist?list=<id>` (a watch URL with
///   `&list=` still detects as the video, not the playlist)
/// - channel: `youtube.com/channel/<id>`, `youtube.com/@<handle>`,
///   `youtube.com/c/<name>`, `youtube.com/user/<name>`
pub fn detect_youtube_url(url: &str) -> Option<DetectedUrl> {
    let url_lower = url.to_ascii_lowercase();
    let is_youtube = url_lower.contains("youtube.com") || url_lower.contains("youtu.be");
    if !is_youtube {
        return None;
    }

    // Playlist pages first: a watch URL with &list= is still a video.
    if url_lower.contains("youtube.com/playlist") {
        if query_param(&url_lower, "list").is_some() {
            return Some(DetectedUrl::Playlist(url.to_string()));
        }
        return None;
    }

    // Channel pages: /channel/<id>, /@<handle>, /c/<name>, /user/<name>.
    let channel_prefixes = [
        "youtube.com/channel/",
        "youtube.com/@",
        "youtube.com/c/",
        "youtube.com/user/",
    ];
    if channel_prefixes.iter().any(|prefix| url_lower.contains(prefix)) {
        return Some(DetectedUrl::Channel(url.to_string()));
    }

    // Video: watch?v=, youtu.be/<id>, /shorts/<id>, /embed/<id>.
    if url_lower.contains("youtu.be/") {
        let id = url_lower
            .split("youtu.be/")
            .nth(1)?
            .split(['?', '#', '/'])
            .next()
            .filter(|s| !s.is_empty())?;
        if is_valid_video_id(id) {
            return Some(DetectedUrl::Video(url.to_string()));
        }
        return None;
    }
    if let Some(id) = query_param(&url_lower, "v") {
        if is_valid_video_id(&id) {
            return Some(DetectedUrl::Video(url.to_string()));
        }
        return None;
    }
    for marker in ["/shorts/", "/embed/"] {
        if let Some(rest) = url_lower.split(marker).nth(1) {
            let id = rest.split(['?', '#', '/']).next().unwrap_or("");
            if is_valid_video_id(id) {
                return Some(DetectedUrl::Video(url.to_string()));
            }
        }
    }
    None
}

/// Recognize a Twitch URL, mirroring PHP's Twitch matchUrl shapes:
///
/// - video: `twitch.tv/videos/<digits>` (canonical id `v<digits>`,
///   PHP's `Str::start($id, 'v')`)
/// - channel: `twitch.tv/<login>` — a single path segment; the
///   `/videos` suffix is the channel's videos listing, also a channel.
///
/// Collections (`twitch.tv/collections/<id>`) are NOT detected in v1:
/// no live collection was available to verify yt-dlp's output shape
/// against (Phase 5), so a pasted collections URL is an unsupported URL
/// rather than a half-verified import.
pub fn detect_twitch_url(url: &str) -> Option<DetectedUrl> {
    let url_lower = url.to_ascii_lowercase();
    let (host, rest) = url_lower.split_once("twitch.tv/")?;
    // Only twitch.tv itself (with or without www) — not clips.twitch.tv
    // or any other subdomain.
    if !(host.is_empty() || host.ends_with("://") || host.ends_with("://www.") || host == "www.") {
        return None;
    }
    // The path, without query/fragment, split into segments.
    let path = rest.split(['?', '#']).next().unwrap_or("");
    let segments: Vec<&str> = path
        .trim_end_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    // Video: /videos/<digits>.
    if segments.len() == 2 && segments[0] == "videos" {
        let id = segments[1];
        if id.len() >= 9 && id.bytes().all(|b| b.is_ascii_digit()) {
            return Some(DetectedUrl::Video(url.to_string()));
        }
        return None;
    }

    // Channel: a bare login, or the login's /videos listing. The obvious
    // site sections are not channels.
    if segments.len() == 1 || (segments.len() == 2 && segments[1] == "videos") {
        let login = segments[0];
        if !matches!(
            login,
            "directory" | "search" | "login" | "signup" | "settings" | "videos" | "collections"
        ) && !login.is_empty()
            && login.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Some(DetectedUrl::Channel(url.to_string()));
        }
    }
    None
}
fn is_valid_video_id(id: &str) -> bool {
    id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The video id from a Twitch VOD URL, canonicalized with the `v`
/// prefix yt-dlp returns as the video's external id (PHP's
/// `Str::start($id, 'v')`). `None` for non-VOD Twitch URLs.
pub fn twitch_video_id(url: &str) -> Option<String> {
    let DetectedUrl::Video(_) = detect_twitch_url(url)? else {
        return None;
    };
    let url_lower = url.to_ascii_lowercase();
    let rest = url_lower.split("twitch.tv/").nth(1)?;
    let path = rest.split(['?', '#']).next().unwrap_or("");
    let id = path.trim_end_matches('/').split('/').nth(1)?;
    (id.len() >= 9 && id.bytes().all(|b| b.is_ascii_digit())).then(|| format!("v{id}"))
}

/// The video id from a YouTube watch/shorts/embed/youtu.be URL, if it
/// parses. The admin queue page uses this to tell whether a download
/// run's video still exists.
pub fn youtube_video_id(url: &str) -> Option<String> {
    let url_lower = url.to_ascii_lowercase();
    if !url_lower.contains("youtube.com") && !url_lower.contains("youtu.be") {
        return None;
    }
    // Indices are found in the lowercased copy but the id is sliced from
    // the original URL: lowercasing is ASCII-only, so byte indices line
    // up, and the id keeps its case (YouTube ids are case-sensitive).
    if let Some(at) = url_lower.find("youtu.be/") {
        let rest = &url[at + "youtu.be/".len()..];
        let id = rest.split(['?', '#', '/']).next().filter(|s| !s.is_empty())?;
        return is_valid_video_id(id).then(|| id.to_string());
    }
    if let Some(id) = query_param_original(url, "v")
        && is_valid_video_id(&id)
    {
        return Some(id);
    }
    for marker in ["/shorts/", "/embed/"] {
        if let Some(at) = url_lower.find(marker) {
            let rest = &url[at + marker.len()..];
            let id = rest.split(['?', '#', '/']).next().unwrap_or("");
            if is_valid_video_id(id) {
                return Some(id.to_string());
            }
        }
    }
    None
}

/// The value of a `?key=value` query parameter from the original URL,
/// matching the key case-insensitively but preserving the value's case.
fn query_param_original(url: &str, key: &str) -> Option<String> {
    let query = url.split('?').nth(1)?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k.eq_ignore_ascii_case(key) && !v.is_empty() {
            return Some(v.split('#').next().unwrap_or("").to_string());
        }
    }
    None
}

/// The value of a `?key=value` query parameter, lowercased.
fn query_param(url_lower: &str, key: &str) -> Option<String> {
    let query = url_lower.split('?').nth(1)?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == key && !v.is_empty() {
            return Some(v.split('#').next().unwrap_or("").to_string());
        }
    }
    None
}
