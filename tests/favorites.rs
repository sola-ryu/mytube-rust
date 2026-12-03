//! Favorites index and toggle endpoints (new in Phase 3).
use app::models::{Channel, Playlist, User, Video};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) -> laravel::Result<()> {
    app.get("/favorites").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_favorites_index_lists_favorited_models(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "Favorite Video",
        channel: &channel,
    })
    .await?;
    let playlist = create!(Playlist {
        channel: &channel,
        external_id: laravel::str::random(18),
        title: "Favorite Playlist",
        description: "A playlist to favorite.",
    })
    .await?;
    user.favorite_videos().attach(&video).await?;
    user.favorite_playlists().attach(&playlist).await?;
    user.favorite_channels().attach(&channel).await?;

    app.get("/favorites")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Favorites/Index")
        .has_count("videos.data", 1)
        .equals("videos.data.0.title", "Favorite Video")
        .has_count("playlists.data", 1)
        .equals("playlists.data.0.title", "Favorite Playlist")
        .has_count("channels.data", 1)
        .equals("channels.data.0.title", channel.title);

    Ok(())
}

#[laravel::test]
async fn toggle_video_attaches_and_detaches(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "Toggle Video",
        channel: &channel,
    })
    .await?;
    let from = format!("/videos/{}", video.uuid);
    let uuid = video.uuid.to_string();

    app.post("/favorites/toggleVideo")
        .acting_as(&user)
        .from(&from)
        .form([("uuid", uuid.as_str()), ("value", "true")])
        .await
        .assert_redirect_to(&from);
    assert_eq!(user.favorite_videos().query().count().await?, 1);

    app.post("/favorites/toggleVideo")
        .acting_as(&user)
        .from(&from)
        .form([("uuid", uuid.as_str()), ("value", "false")])
        .await
        .assert_redirect_to(&from);
    assert_eq!(user.favorite_videos().query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn toggle_video_defaults_to_attaching(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = Channel::factory().create().await?;
    let video = create!(Video::factory() {
        title: "Default Toggle Video",
        channel: &channel,
    })
    .await?;

    // PHP's `value` defaults to true when omitted.
    let from = format!("/videos/{}", video.uuid);
    let uuid = video.uuid.to_string();
    app.post("/favorites/toggleVideo")
        .acting_as(&user)
        .from(&from)
        .form([("uuid", uuid.as_str())])
        .await
        .assert_redirect_to(&from);
    assert_eq!(user.favorite_videos().query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn toggle_video_with_an_unknown_uuid_is_a_404(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/favorites/toggleVideo")
        .acting_as(&user)
        .from("/videos")
        .form([("uuid", "123e4567-e89b-42d3-a456-426614174000".to_string())])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn toggle_playlist_attaches(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = Channel::factory().create().await?;
    let playlist = create!(Playlist {
        channel: &channel,
        external_id: laravel::str::random(18),
        title: "Toggle Playlist",
        description: "A playlist to favorite.",
    })
    .await?;

    let from = format!("/playlists/{}", playlist.uuid);
    let uuid = playlist.uuid.to_string();
    app.post("/favorites/togglePlaylist")
        .acting_as(&user)
        .from(&from)
        .form([("uuid", uuid.as_str()), ("value", "true")])
        .await
        .assert_redirect_to(&from);
    assert_eq!(user.favorite_playlists().query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn toggle_channel_attaches(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let channel = Channel::factory().create().await?;

    let from = format!("/channels/{}", channel.uuid);
    let uuid = channel.uuid.to_string();
    app.post("/favorites/toggleChannel")
        .acting_as(&user)
        .from(&from)
        .form([("uuid", uuid.as_str()), ("value", "true")])
        .await
        .assert_redirect_to(&from);
    assert_eq!(user.favorite_channels().query().count().await?, 1);

    Ok(())
}
