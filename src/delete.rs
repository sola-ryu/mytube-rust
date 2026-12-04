//! Archive deletions, mirroring PHP's model `delete()` methods
//! (`app/Models/{Video,Channel,Playlist,VideoFile}.php`) — but not copied
//! blindly. The differences that matter:
//!
//! - PHP unlinked the stored thumbnail/poster value unconditionally
//!   (`@unlink($this->thumbnail_url)`). In Rust those columns usually
//!   hold remote URLs (e.g. `i.ytimg.com`), so a value is only unlinked
//!   when it resolves to a local file under one of the deployment's media
//!   roots (see [`local_path`]) — a URL never reaches the filesystem.
//! - PHP relied on database cascades for the dependent rows; the ideal
//!   schema has no `ON DELETE CASCADE`, so every dependent row
//!   (playlist items, favorites, files) is removed explicitly, in an
//!   order that never leaves a dangling reference behind.
//! - Import runs/errors reference their subject by URL string, not by
//!   foreign key, so deleting an entity leaves its runs as history; a
//!   `Pending` download run for a deleted video is flagged stale by the
//!   queue page's pruning (Phase 4), not deleted here.

use std::path::{Component, Path, PathBuf};

use crate::config::mytube::MyTube;
use crate::models::{Channel, Playlist, PlaylistItem, Video};

/// Delete a video: its playlist items, its favorites, its file rows
/// (unlinking the files on disk when `files` is set), its local
/// thumbnail/poster files, then the row itself. PHP
/// `Video::delete($files)`.
pub async fn delete_video(video: &Video, files: bool, config: &MyTube) -> laravel::Result<()> {
    let mut video = video.clone();
    video.load(Video::files).await?;
    video.load(Video::favorite_users).await?;
    for user in &video.favorite_users {
        video.favorite_users().detach(user).await?;
    }
    PlaylistItem::query()
        .filter(PlaylistItem::video_id.eq(video.uuid))
        .delete()
        .await?;
    for file in &video.files {
        if files {
            let _ = std::fs::remove_file(&file.path);
        }
        file.clone().delete().await?;
    }
    unlink_if_local(video.thumbnail_url.as_deref(), config);
    unlink_if_local(video.poster_url.as_deref(), config);
    video.delete().await?;
    Ok(())
}

/// Delete a playlist: with `videos`, each item's video goes too (with
/// the `files` flag); otherwise just the items. Then the playlist's
/// favorites and the row itself. PHP `Playlist::delete($videos, $files)`.
pub async fn delete_playlist(playlist: &Playlist, videos: bool, files: bool, config: &MyTube) -> laravel::Result<()> {
    let mut playlist = playlist.clone();
    playlist.load(Playlist::items).await?;
    if videos {
        for item in &playlist.items {
            // The item goes first (PHP), then its video — which also
            // drops the video from every other playlist.
            item.clone().delete().await?;
            if let Some(video_id) = item.video_id
                && let Some(video) = Video::query().filter(Video::uuid.eq(video_id)).first().await?
            {
                delete_video(&video, files, config).await?;
            }
        }
    } else {
        PlaylistItem::query()
            .filter(PlaylistItem::playlist_id.eq(playlist.uuid))
            .delete()
            .await?;
    }
    playlist.load(Playlist::favorite_users).await?;
    for user in &playlist.favorite_users {
        playlist.favorite_users().detach(user).await?;
    }
    playlist.delete().await?;
    Ok(())
}

/// Delete a channel: with `playlist_videos`, each playlist goes with its
/// videos (and the `files` flag); with `files`, each remaining video goes
/// with its files. Whatever is left is deleted rows-only, then the
/// channel's favorites, its local thumbnail, and the row itself. PHP
/// `Channel::delete($playlist_videos, $files)`.
pub async fn delete_channel(
    channel: &Channel,
    playlist_videos: bool,
    files: bool,
    config: &MyTube,
) -> laravel::Result<()> {
    let mut channel = channel.clone();
    channel.load(Channel::playlists).await?;
    channel.load(Channel::videos).await?;
    if playlist_videos {
        for playlist in &channel.playlists {
            if let Some(playlist) = Playlist::query()
                .filter(Playlist::uuid.eq(playlist.uuid))
                .first()
                .await?
            {
                delete_playlist(&playlist, true, files, config).await?;
            }
        }
    }
    if files {
        for video in &channel.videos {
            if let Some(video) = Video::query().filter(Video::uuid.eq(video.uuid)).first().await? {
                delete_video(&video, true, config).await?;
            }
        }
    }
    // Whatever is left goes rows-only: the per-video delete below still
    // cleans each video's items, favorites, and files rows.
    let remaining_playlists = Playlist::query()
        .filter(Playlist::channel_id.eq(channel.uuid))
        .get()
        .await?;
    for playlist in remaining_playlists {
        delete_playlist(&playlist, false, false, config).await?;
    }
    let remaining_videos = Video::query().filter(Video::channel_id.eq(channel.uuid)).get().await?;
    for video in remaining_videos {
        delete_video(&video, false, config).await?;
    }
    channel.load(Channel::favorite_users).await?;
    for user in &channel.favorite_users {
        channel.favorite_users().detach(user).await?;
    }
    unlink_if_local(channel.thumbnail_url.as_deref(), config);
    channel.delete().await?;
    Ok(())
}

/// Unlink a stored thumbnail/poster value when it names a local file.
/// Remote URLs and unmapped values are left alone.
fn unlink_if_local(value: Option<&str>, config: &MyTube) {
    if let Some(path) = value.and_then(|value| local_path(value, config)) {
        let _ = std::fs::remove_file(path);
    }
}

/// Resolve a stored value to a local file under one of the deployment's
/// media roots, or `None` when it must not be touched.
///
/// - A value matching a `VIDEO_FILE_URL_PREFIXES` entry maps back through
///   its paired `VIDEO_FILE_FILESYSTEM_PREFIXES` entry (the sidecar
///   thumbnail case: the URL is public, the file is local).
/// - A plain path is taken as-is; a URL with a scheme (or
///   protocol-relative) is never a path.
/// - Either way the result must sit under a media root — the download
///   dir, `storage/app`, or a configured filesystem prefix — so a stray
///   absolute path can never unlink outside the archive.
fn local_path(value: &str, config: &MyTube) -> Option<PathBuf> {
    if value.is_empty() {
        return None;
    }
    let candidate = mapped_path(value, config).or_else(|| {
        if value.contains("://") || value.starts_with("//") {
            None
        } else {
            Some(PathBuf::from(value))
        }
    })?;
    let absolute = absolute(&candidate);
    media_roots(config)
        .iter()
        .any(|root| absolute.starts_with(root))
        .then_some(absolute)
}

/// Map a prefix-mapped public URL back to its filesystem path.
fn mapped_path(value: &str, config: &MyTube) -> Option<PathBuf> {
    // Generated thumbnails: `/thumbs/generated/<uuid>@360p.jpg` maps back
    // to `storage/app/thumbs/generated/<uuid>@360p.jpg` (same URL the
    // proxy serves them at). Checked first — the thumbs prefix is fixed,
    // while the video prefixes are operator-configured.
    if let Some(relative) = value.strip_prefix(crate::import::thumbs::URL_PREFIX) {
        return Some(PathBuf::from(crate::import::thumbs::THUMBS_DIR).join(relative));
    }
    for (filesystem_prefix, url_prefix) in config
        .video_file_filesystem_prefixes
        .iter()
        .zip(config.video_file_url_prefixes.iter())
    {
        let url_prefix = url_prefix.trim_end_matches('/');
        if url_prefix.is_empty() {
            continue;
        }
        if let Some(relative) = value.strip_prefix(url_prefix) {
            let relative = relative.trim_start_matches('/');
            return Some(PathBuf::from(filesystem_prefix.trim_end_matches('/')).join(relative));
        }
    }
    None
}

/// The media roots: the download dir, the app storage dir, and every
/// configured filesystem prefix — all absolutized against the working
/// directory, which is the app root in both bare-metal and container
/// deploys.
fn media_roots(config: &MyTube) -> Vec<PathBuf> {
    let mut roots = vec![
        absolute(Path::new("storage/app")),
        absolute(Path::new(&config.download_dir)),
    ];
    roots.extend(
        config
            .video_file_filesystem_prefixes
            .iter()
            .map(|prefix| absolute(Path::new(prefix))),
    );
    roots
}

/// Absolutize a path against the working directory and resolve `.` / `..`
/// lexically, so the containment check below cannot be fooled by a
/// `storage/app/../secret` style value.
fn absolute(path: &Path) -> PathBuf {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}
