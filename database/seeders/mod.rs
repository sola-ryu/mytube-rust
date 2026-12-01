use laravel::db::seeder;
use laravel::model::{create, update};

use crate::models::{Channel, Playlist, PlaylistItem, Role, User, Video, VideoFile};

/// Sample data mirroring the PHP `DatabaseSeeder` (4 channels x 8 videos +
/// 1 playlist with 3 items) plus the cases Phase 1 exercises: an admin
/// user, an unlisted/private video, a livestream, videos with files at
/// several resolutions (including a portrait one), a video with no files,
/// and a Twitter channel (whose playlists page must 404).
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
        role: Role::Admin,
    })
    .await?;

    let youtube = Channel::factory().create().await?;
    let youtube2 = Channel::factory().create().await?;
    let twitch = Channel::factory()
        .state(|channel, _| channel.r#type("twitch"))
        .create()
        .await?;
    let twitter = Channel::factory()
        .state(|channel, _| channel.r#type("twitter"))
        .create()
        .await?;

    let mut all_videos = Vec::new();
    for channel in [&youtube, &youtube2, &twitch, &twitter] {
        // PHP's VideoFactory derives source_type from the channel; the Rust
        // factory defaults to "youtube", so set it per channel here.
        let channel_type = channel.r#type.clone();
        let videos = Video::factory()
            .for_(Video::channel, channel)
            .state(move |video, _| video.source_type(channel_type.clone()))
            .count(8)
            .create()
            .await?;
        all_videos.extend(videos);
    }

    // Give the first YouTube channel's videos local files at assorted
    // resolutions; leave the rest file-less (embed/no-file cases).
    let first = &all_videos[0];
    create!(VideoFile {
        video: first,
        path: "/storage/Videos/first-1080p.mp4",
        mime_type: "video/mp4",
        size: 1_234_567_890,
        width: 1920,
        height: 1080,
        duration: 754,
    })
    .await?;
    create!(VideoFile {
        video: first,
        path: "/storage/Videos/first-720p.mp4",
        mime_type: "video/mp4",
        size: 654_321_000,
        width: 1280,
        height: 720,
        duration: 754,
    })
    .await?;
    let second = &all_videos[1];
    create!(VideoFile {
        video: second,
        path: "/storage/Videos/second-4k.mp4",
        mime_type: "video/mp4",
        size: 4_000_000_000,
        width: 3840,
        height: 2160,
        duration: 3600,
    })
    .await?;
    let portrait = &all_videos[2];
    create!(VideoFile {
        video: portrait,
        path: "/storage/Videos/portrait.mp4",
        mime_type: "video/mp4",
        size: 123_456_789,
        width: 720,
        height: 1280,
        duration: 61,
    })
    .await?;

    // Visibility / livestream cases on the second channel's videos.
    let mut unlisted = all_videos[8].clone();
    update!(unlisted {
        source_visibility: "unlisted"
    })
    .await?;
    let mut private = all_videos[9].clone();
    update!(private {
        source_visibility: "private"
    })
    .await?;
    let mut live = all_videos[10].clone();
    update!(live { is_livestream: true }).await?;

    let playlist = create!(Playlist {
        channel: &youtube,
        uuid: format!("PL{}", laravel::str::random(32)),
        title: "Sample playlist",
        description: "Three videos from the first channel.",
        published_at: laravel::now(),
    })
    .await?;
    for (position, video) in all_videos[0..3].iter().enumerate() {
        create!(PlaylistItem {
            playlist: &playlist,
            video,
            uuid: laravel::str::random(30),
            position: position as i64,
        })
        .await?;
    }

    // Favorites for the test user (read-only in Phase 1).
    user.favorite_videos().attach(&all_videos[0]).await?;
    user.favorite_playlists().attach(&playlist).await?;
    user.favorite_channels().attach(&youtube).await?;

    Ok(())
}
