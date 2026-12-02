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
            SourceType::Twitter => channel_custom_url
                .map(|custom_url| format!("https://twitter.com/{custom_url}/status/{external_id}")),
            SourceType::Floatplane => {
                Some(format!("https://www.floatplane.com/post/{external_id}"))
            }
        }
    }

    /// Public URL of a channel on its source platform.
    pub fn channel_link(
        self,
        external_id: &str,
        custom_url: Option<&str>,
        username: Option<&str>,
    ) -> Option<String> {
        match self {
            SourceType::Youtube => Some(match username {
                Some(username) => format!("https://www.youtube.com/@{username}"),
                None => format!("https://www.youtube.com/channel/{external_id}"),
            }),
            SourceType::Twitch => {
                custom_url.map(|custom_url| format!("https://www.twitch.tv/{custom_url}"))
            }
            SourceType::Twitter => {
                custom_url.map(|custom_url| format!("https://twitter.com/{custom_url}"))
            }
            SourceType::Floatplane => custom_url
                .map(|custom_url| format!("https://www.floatplane.com/channel/{custom_url}")),
        }
    }
}

/// What kind of thing a URL points at, as detected from the URL itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetectedUrl {
    Video(String),
    Playlist(String),
    Channel(String),
}

impl DetectedUrl {
    pub fn external_id(&self) -> &str {
        match self {
            DetectedUrl::Video(id) | DetectedUrl::Playlist(id) | DetectedUrl::Channel(id) => id,
        }
    }
}
