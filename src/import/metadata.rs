//! Derive model columns from yt-dlp JSON, and strip the bulky re-derivable
//! fields before the raw JSON is stored.
//!
//! This module is pure: no database, no subprocesses. It mirrors the PHP
//! `Video::importUsingLocalMetadata` / `Channel` upsert derivation (see
//! `IDEAL-NOTES.md` for the field mapping) so the engine can reproduce
//! PHP's filesystem-import results on real archive data.
//!
//! Stripping (Phase 1, Alan's decision): `automatic_captions` and `formats`
//! are removed from the stored raw JSON. Both are re-derivable from the
//! sidecar `.info.json` if ever needed, and format URLs go stale anyway.
//! Derived columns (title, duration, width/height, thumbnail) are computed
//! *before* stripping, so nothing is lost.

use laravel::time::{Timestamp, civil};
use serde_json::Value;

use crate::models::{SourceType, Visibility};

/// Columns derived from a yt-dlp video JSON object, plus the stripped raw JSON.
#[derive(Debug, Clone)]
pub struct VideoMeta {
    pub external_id: String,
    pub title: String,
    pub description: String,
    pub channel_external_id: Option<String>,
    pub channel_title: Option<String>,
    pub visibility: Visibility,
    pub is_livestream: bool,
    pub duration: Option<i64>,
    pub published_at: Option<Timestamp>,
    pub thumbnail_url: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub filesize_approx: Option<i64>,
    /// Raw yt-dlp JSON with `automatic_captions` and `formats` stripped.
    pub raw: Value,
}

/// Columns derived from a yt-dlp channel JSON object, plus the stripped raw JSON.
#[derive(Debug, Clone)]
pub struct ChannelMeta {
    pub external_id: String,
    pub title: String,
    pub description: String,
    pub custom_url: Option<String>,
    pub country: Option<String>,
    pub thumbnail_url: Option<String>,
    pub published_at: Option<Timestamp>,
    /// Raw yt-dlp JSON with `automatic_captions` and `formats` stripped.
    pub raw: Value,
}

/// Columns derived from a yt-dlp playlist JSON object, plus the stripped raw JSON.
#[derive(Debug, Clone)]
pub struct PlaylistMeta {
    pub external_id: String,
    pub title: String,
    pub description: String,
    pub channel_external_id: Option<String>,
    pub channel_title: Option<String>,
    /// Raw yt-dlp JSON with `automatic_captions` and `formats` stripped.
    pub raw: Value,
}

/// Suffix yt-dlp puts on a Twitch channel's videos-listing title
/// (`"<login> - All Videos sorted by Date"`). Only that listing produces
/// it — a YouTube channel title never ends this way — so it is a safe
/// marker for the Twitch channel-videos shape in [`parse_channel`] and
/// the engine's Twitch channel fallback.
pub const TWITCH_VIDEOS_LISTING_SUFFIX: &str = " - All Videos sorted by Date";

/// Remove the bulky re-derivable fields from a yt-dlp JSON object, in place.
///
/// `automatic_captions` is ~75% of a typical sidecar; `formats` carries
/// per-format URLs that go stale. Both can be re-derived from the sidecar
/// file if ever needed.
pub fn strip_metadata(json: &mut Value) {
    if let Some(obj) = json.as_object_mut() {
        obj.remove("automatic_captions");
        obj.remove("formats");
    }
}

/// Does the stored raw JSON contain a stripped field? (Test helper.)
pub fn is_stripped(json: &Value) -> bool {
    match json.as_object() {
        Some(obj) => !obj.contains_key("automatic_captions") && !obj.contains_key("formats"),
        None => true,
    }
}

/// Parse a yt-dlp video JSON object into derived columns.
///
/// Requires `id`. Missing optional fields degrade to PHP's defaults:
/// title falls back to the id, description to `""`, visibility to public.
pub fn parse_video(json: &Value) -> Result<VideoMeta, String> {
    let external_id = json
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "video JSON has no id".to_string())?
        .to_string();

    let title = json
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| external_id.clone());

    let description = json
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_default();

    let channel_external_id = json
        .get("channel_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let channel_title = json
        .get("channel")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            json.get("uploader")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

    let visibility = normalize_visibility(json.get("availability").and_then(Value::as_str).unwrap_or("public"));

    let is_livestream = json.get("is_live").and_then(Value::as_bool).unwrap_or(false)
        || json
            .get("live_status")
            .and_then(Value::as_str)
            .is_some_and(|s| s == "is_live");

    let duration = json.get("duration").and_then(value_to_i64);

    let published_at = published_at_from_json(json);

    let thumbnail_url = thumbnail_from_json(json);

    let width = json.get("width").and_then(value_to_i64);
    let height = json.get("height").and_then(value_to_i64);
    let filesize_approx = json.get("filesize_approx").and_then(value_to_i64);

    let mut raw = json.clone();
    strip_metadata(&mut raw);

    Ok(VideoMeta {
        external_id,
        title,
        description,
        channel_external_id,
        channel_title,
        visibility,
        is_livestream,
        duration,
        published_at,
        thumbnail_url,
        width,
        height,
        filesize_approx,
        raw,
    })
}

/// Parse a yt-dlp channel JSON object into derived columns.
///
/// Channel ids: `channel_id` first, then `id` (the flat-playlist channel
/// object uses `id` for the channel id). Title falls back through
/// `channel` / `title` / `uploader` to `"Unknown Channel"`, mirroring PHP.
///
/// Twitch: a channel's videos page arrives as a playlist titled
/// `"<login> - All Videos sorted by Date"` with `id` = the login — the
/// listing title is not the channel's title, so it is replaced by the
/// login, and the login becomes the `custom_url` (PHP keys Twitch
/// channels by login, and `channel_link` builds `twitch.tv/<login>`).
pub fn parse_channel(json: &Value) -> Result<ChannelMeta, String> {
    let external_id = json
        .get("channel_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| json.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()))
        .ok_or_else(|| "channel JSON has no id".to_string())?
        .to_string();

    let mut title = json
        .get("channel")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| json.get("title").and_then(Value::as_str).filter(|s| !s.is_empty()))
        .or_else(|| json.get("uploader").and_then(Value::as_str).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .unwrap_or_else(|| "Unknown Channel".to_string());

    // A Twitch channel-videos listing: the title is the listing's, not
    // the channel's — use the login (the `id`) instead.
    let is_twitch_listing = title.ends_with(TWITCH_VIDEOS_LISTING_SUFFIX);
    if is_twitch_listing {
        title = external_id.clone();
    }

    let description = json
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_default();

    let mut custom_url = custom_url_from_json(json);
    if custom_url.is_none() && is_twitch_listing {
        custom_url = Some(external_id.clone());
    }
    let country = json
        .get("country")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let thumbnail_url = thumbnail_from_json(json);
    let published_at = published_at_from_json(json);

    let mut raw = json.clone();
    strip_metadata(&mut raw);

    Ok(ChannelMeta {
        external_id,
        title,
        description,
        custom_url,
        country,
        thumbnail_url,
        published_at,
        raw,
    })
}

/// Parse a yt-dlp playlist JSON object into derived columns.
pub fn parse_playlist(json: &Value) -> Result<PlaylistMeta, String> {
    let external_id = json
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "playlist JSON has no id".to_string())?
        .to_string();

    let title = json
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| external_id.clone());

    let description = json
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_default();

    let channel_external_id = json
        .get("channel_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let channel_title = json
        .get("channel")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            json.get("uploader")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

    let mut raw = json.clone();
    strip_metadata(&mut raw);

    Ok(PlaylistMeta {
        external_id,
        title,
        description,
        channel_external_id,
        channel_title,
        raw,
    })
}

/// Map a yt-dlp `availability` string to a visibility, mirroring PHP's
/// `normalizeVisibility`: only `private` and `unlisted` survive, everything
/// else is public.
pub fn normalize_visibility(availability: &str) -> Visibility {
    match availability {
        "private" => Visibility::Private,
        "unlisted" => Visibility::Unlisted,
        _ => Visibility::Public,
    }
}

/// Derive a channel's `custom_url` the PHP way: `uploader_id` minus its
/// leading `@`, else the last path segment of `channel_url`.
pub fn custom_url_from_json(json: &Value) -> Option<String> {
    if let Some(uploader_id) = json.get("uploader_id").and_then(Value::as_str) {
        let custom = uploader_id.strip_prefix('@').unwrap_or(uploader_id);
        if !custom.is_empty() {
            return Some(custom.to_string());
        }
    }
    if let Some(url) = json.get("channel_url").and_then(Value::as_str) {
        let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if !last.is_empty() {
            return Some(last.to_string());
        }
    }
    None
}

/// Derive `published_at` from a yt-dlp JSON object: an epoch `timestamp`
/// (or `release_timestamp`) first, then a `YYYYMMDD` `upload_date`
/// (or `release_date`) at midnight UTC. Returns `None` when neither exists.
pub fn published_at_from_json(json: &Value) -> Option<Timestamp> {
    for key in ["timestamp", "release_timestamp"] {
        if let Some(ts) = json.get(key).and_then(value_to_i64) {
            return Timestamp::from_second(ts).ok();
        }
    }
    for key in ["upload_date", "release_date"] {
        if let Some(date) = json.get(key).and_then(Value::as_str)
            && let Some(ts) = timestamp_from_yyyymmdd(date)
        {
            return Some(ts);
        }
    }
    None
}

/// `YYYYMMDD` -> midnight UTC as a `Timestamp`. Returns `None` on bad input.
pub fn timestamp_from_yyyymmdd(date: &str) -> Option<Timestamp> {
    if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parsed = civil::Date::strptime("%Y%m%d", date).ok()?;
    let zoned = parsed.at(0, 0, 0, 0).in_tz("UTC").ok()?;
    Some(zoned.timestamp())
}

/// Pick a thumbnail URL: the top-level `thumbnail` first, else the widest
/// entry in the `thumbnails` list (ties keep the first, i.e. the highest
/// resolution yt-dlp listed last wins only when strictly wider).
pub fn thumbnail_from_json(json: &Value) -> Option<String> {
    if let Some(url) = json.get("thumbnail").and_then(Value::as_str)
        && !url.is_empty()
    {
        return Some(url.to_string());
    }
    let mut best: Option<(&str, i64)> = None;
    if let Some(thumbnails) = json.get("thumbnails").and_then(Value::as_array) {
        for thumb in thumbnails {
            let Some(url) = thumb.get("url").and_then(Value::as_str) else {
                continue;
            };
            if url.is_empty() {
                continue;
            }
            let width = thumb.get("width").and_then(value_to_i64).unwrap_or(0);
            if best.is_none_or(|(_, w)| width > w) {
                best = Some((url, width));
            }
        }
    }
    best.map(|(url, _)| url.to_string())
}

/// A JSON number as i64, accepting floats (rounded) the way yt-dlp's
/// `duration` sometimes arrives.
pub fn value_to_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f.round() as i64)),
        _ => None,
    }
}

/// Canonicalize a video id for a source. YouTube ids are already canonical
/// (identity); other sources plug their normalization in here so the
/// engine never keys off a non-canonical id.
pub fn canonicalize_id(source_type: SourceType, id: &str) -> String {
    match source_type {
        SourceType::Youtube => id.to_string(),
        SourceType::Twitch => id.to_string(),
        SourceType::Twitter => id.to_string(),
        SourceType::Floatplane => id.to_string(),
    }
}
