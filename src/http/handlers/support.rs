use laravel::http::Request;
use laravel::pagination::Paginator;
use laravel::view::minijinja::Value;
use serde::Serialize;

use crate::models::{Channel, Playlist, User, Video, VideoFile};

/// Source types and display names for the filter components (PHP: the
/// `$sources` view data, built from the tagged `sources`), as a JSON map.
pub fn sources_json() -> serde_json::Value {
    serde_json::json!({
        "youtube": "YouTube",
        "twitch": "Twitch",
        "twitter": "Twitter",
        "floatplane": "Floatplane",
    })
}

/// Convert integer seconds to human-readable time (PHP `format_time`):
/// `754` -> `12:34`, `3600` -> `1:00:00`, `45` -> `45s`.
pub fn format_time(seconds: i64) -> String {
    let hours = seconds.div_euclid(3600);
    let minutes = (seconds - hours * 3600).div_euclid(60);
    let seconds = seconds - hours * 3600 - minutes * 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else if minutes > 0 {
        format!("{minutes}:{seconds:02}")
    } else {
        format!("{seconds}s")
    }
}

/// Escape HTML, then linkify URLs and `#hashtags` (PHP `format_description`).
/// Returns trusted HTML; render with the `description` template filter.
pub fn format_description(description: &str) -> String {
    let escaped = html_escape(description);
    let linked = linkify_urls(&escaped);
    linkify_hashtags(&linked)
}

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            _ => out.push(ch),
        }
    }
    out
}

fn linkify_urls(text: &str) -> String {
    let class = "text-primary-600 hover:text-primary-700 dark:text-primary-400 dark:hover:text-primary-300";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("http://").or(rest.find("https://")) {
        let (before, url_rest) = rest.split_at(start);
        out.push_str(before);
        let end = url_rest
            .find(|c: char| c.is_whitespace() || c == ']' || c == ')')
            .unwrap_or(url_rest.len());
        let (url, after) = url_rest.split_at(end);
        out.push_str(&format!(
            "<a href=\"{url}\" class=\"{class}\" target=\"_blank\" rel=\"noopener noreferrer\">{url}</a>"
        ));
        rest = after;
    }
    out.push_str(rest);
    out
}

fn linkify_hashtags(text: &str) -> String {
    let class = "text-primary-600 hover:text-primary-700 dark:text-primary-400 dark:hover:text-primary-300";
    let mut out = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch == '#'
            && (i == 0 || text[..i].ends_with(char::is_whitespace))
            && let Some((_, next)) = chars.peek()
            && (next.is_ascii_alphanumeric() || *next == '_' || *next == '-')
        {
            let mut tag = String::new();
            while let Some((_, c)) = chars.peek() {
                if c.is_ascii_alphanumeric() || *c == '_' || *c == '-' {
                    tag.push(*c);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push_str(&format!("<a href=\"/search?q={tag}\" class=\"{class}\">#{tag}</a>"));
        } else {
            out.push(ch);
        }
    }
    out
}

/// Parse a query value the way PHP's `boolean` validation rule does.
pub fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

/// A playlist plus its total video duration (PHP `withDuration()`).
/// Serializes exactly like a `Playlist`, with an added `duration` field.
#[derive(Serialize)]
pub struct PlaylistCard {
    #[serde(flatten)]
    pub playlist: Playlist,
    pub duration: i64,
}

pub async fn playlist_cards(playlists: Vec<Playlist>) -> laravel::Result<Vec<PlaylistCard>> {
    let ids: Vec<i64> = playlists.iter().map(|playlist| playlist.id).collect();
    let durations = Playlist::durations_for(&ids).await?;
    Ok(playlists
        .into_iter()
        .map(|playlist| {
            let duration = durations.get(&playlist.id).copied().unwrap_or(0);
            PlaylistCard { playlist, duration }
        })
        .collect())
}

/// Same, for a paginated list, preserving the paginator's links.
pub async fn playlist_card_page(page: Paginator<Playlist>) -> laravel::Result<Paginator<PlaylistCard>> {
    let ids: Vec<i64> = page.items().iter().map(|playlist| playlist.id).collect();
    let durations = Playlist::durations_for(&ids).await?;
    Ok(page.map(|playlist| PlaylistCard {
        duration: durations.get(&playlist.id).copied().unwrap_or(0),
        playlist,
    }))
}

/// Playlist cards with no duration (PHP pages that don't call
/// `withDuration()`, e.g. a channel's search results).
pub fn playlist_cards_plain(playlists: Vec<Playlist>) -> Vec<PlaylistCard> {
    playlists
        .into_iter()
        .map(|playlist| PlaylistCard { playlist, duration: 0 })
        .collect()
}

/// The file info the download menu needs (PHP `VideoController::show`
/// `$files` mapping), with the URL resolved through the prefix mappings.
#[derive(Serialize)]
pub struct FileView {
    pub id: i64,
    pub url: Option<String>,
    pub size: Option<i64>,
    pub height: Option<i64>,
    pub mime_type: String,
}

pub fn file_views(
    files: &[VideoFile],
    config: &laravel::config::Section<crate::config::mytube::MyTube>,
) -> Vec<FileView> {
    files
        .iter()
        .map(|file| FileView {
            id: file.id,
            url: file.url(config),
            size: file.size,
            height: file.height,
            mime_type: file.mime_type.clone(),
        })
        .collect()
}

/// Whether the logged-in user has favorited a model (PHP:
/// `FavoriteToggle::isFavorite`). Guests are never favorites. Only used on
/// single-model pages, matching where PHP renders the toggle.
pub async fn is_favorite(request: &Request, kind: &str, id: i64) -> laravel::Result<bool> {
    let user: Option<User> = request.user().await?;
    let Some(user) = user else {
        return Ok(false);
    };
    let count = match kind {
        "video" => user.favorite_videos().query().filter(Video::id.eq(id)).count().await?,
        "playlist" => {
            user.favorite_playlists()
                .query()
                .filter(Playlist::id.eq(id))
                .count()
                .await?
        }
        "channel" => {
            user.favorite_channels()
                .query()
                .filter(Channel::id.eq(id))
                .count()
                .await?
        }
        _ => 0,
    };
    Ok(count > 0)
}

// --- Template helpers -----------------------------------------------------
//
// MiniJinja templates only see serialized values, not model methods, so the
// source-link logic lives here as functions over serialized values. They
// reuse the pure `*_for` helpers in the models and treat any missing or
// mistyped field as "no link", exactly like a null in PHP.

fn value_str(value: &Value, key: &str) -> Option<String> {
    let field = value.get_attr(key).ok()?;
    if field.is_none() {
        return None;
    }
    field.as_str().map(|s| s.to_string())
}

fn value_nested(value: &Value, key: &str) -> Option<Value> {
    let field = value.get_attr(key).ok()?;
    if field.is_none() {
        return None;
    }
    Some(field)
}

/// `{{ channel_source_link(channel) }}`.
pub fn channel_source_link(channel: Value) -> Option<String> {
    let type_ = value_str(&channel, "type")?;
    let uuid = value_str(&channel, "uuid")?;
    let custom_url = value_str(&channel, "custom_url");
    let username = value_nested(&channel, "metadata").and_then(|metadata| value_str(&metadata, "username"));
    crate::models::channel_source_link_for(&type_, &uuid, custom_url.as_deref(), username.as_deref())
}

/// `{{ video_source_link(video) }}`.
pub fn video_source_link(video: Value) -> Option<String> {
    let source_type = value_str(&video, "source_type")?;
    let uuid = value_str(&video, "uuid")?;
    let channel_custom_url = value_nested(&video, "channel").and_then(|channel| value_str(&channel, "custom_url"));
    crate::models::video_source_link_for(&source_type, &uuid, channel_custom_url.as_deref())
}

/// `{{ playlist_source_link(playlist) }}`. The channel may be missing
/// (playlists can be channel-less), in which case there is no link.
pub fn playlist_source_link(playlist: Value) -> Option<String> {
    let uuid = value_str(&playlist, "uuid")?;
    let channel_type = value_nested(&playlist, "channel").and_then(|channel| value_str(&channel, "type"))?;
    match channel_type.as_str() {
        "youtube" => Some(format!("https://www.youtube.com/playlist?list={uuid}")),
        "twitch" => Some(format!("https://www.twitch.tv/collections/{uuid}")),
        _ => None,
    }
}

/// `{{ description|limit(120) }}` — PHP `Str::limit`: the first N
/// characters plus "..." when longer.
pub fn limit_text(value: String, length: u64) -> String {
    let length = length as usize;
    if value.chars().count() > length {
        let truncated: String = value.chars().take(length).collect();
        format!("{truncated}...")
    } else {
        value
    }
}
