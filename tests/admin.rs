//! Admin pages and actions (Phase 4): auth gating, the dashboard, the
//! import forms (inline video imports, queued playlist/channel imports),
//! the missing page with its download triggers, and the queue page with
//! retry + stale-run pruning.

use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

use app::jobs::{DownloadVideo, ProcessChannelImport, ProcessPlaylistImport};
use app::models::{
    Channel, ImportError, ImportRun, ImportRunKind, ImportRunStatus, Playlist, Role, SourceType, User, Video, VideoFile,
};

async fn admin_user() -> laravel::Result<User> {
    create!(User::factory() { role: Role::Admin }).await
}

async fn regular_user() -> laravel::Result<User> {
    User::factory().create().await
}

/// The fixture video, imported from the test source (metadata only, no
/// local file).
async fn fixture_video(app: &Application) -> laravel::Result<Video> {
    app.command("import:url test://video/3U8utWFgIpA")
        .await
        .assert_successful();
    Ok(Video::query()
        .filter(Video::external_id.eq("3U8utWFgIpA"))
        .first()
        .await?
        .unwrap())
}

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) -> laravel::Result<()> {
    app.get("/admin").await.assert_redirect_to("/login");
    app.get("/admin/missing").await.assert_redirect_to("/login");
    app.get("/admin/queue").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn non_admin_users_get_403(app: Application) -> laravel::Result<()> {
    let user = regular_user().await?;

    app.get("/admin").acting_as(&user).await.assert_status(403);
    app.post("/admin/videos")
        .acting_as(&user)
        .from("/admin")
        .form([("urls", "test://video/3U8utWFgIpA")])
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn admin_dashboard_shows_counts_and_users(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let _other = regular_user().await?;
    let channel = Channel::factory().create().await?;
    let _video = create!(Video::factory() {
        title: "Dashboard Video",
        channel: &channel,
    })
    .await?;
    let _playlist = create!(Playlist {
        channel: &channel,
        external_id: laravel::str::random(18),
        title: "Dashboard Playlist",
        description: "A playlist for the dashboard.",
    })
    .await?;
    let _run = create!(ImportRun::factory() {
        kind: ImportRunKind::Url,
        subject: "test://video/3U8utWFgIpA",
    })
    .await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Index")
        .equals("video_count", 1)
        .equals("channel_count", 1)
        .equals("playlist_count", 1)
        .equals("missing_count", 1)
        .has_count("runs", 1)
        .has_count("users", 2);

    Ok(())
}

#[laravel::test]
async fn admin_import_videos_runs_inline(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;

    app.post("/admin/videos")
        .acting_as(&admin)
        .from("/admin")
        .form([("urls", "test://video/3U8utWFgIpA\ntest://video/hlB1eoX40fU")])
        .await
        .assert_redirect_to("/admin");

    assert_eq!(Video::query().count().await?, 2);
    assert_eq!(
        ImportRun::query()
            .filter(ImportRun::status.eq(ImportRunStatus::Done))
            .count()
            .await?,
        2
    );
    assert_eq!(ImportError::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn admin_import_videos_rejects_a_playlist_url(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;

    app.post("/admin/videos")
        .acting_as(&admin)
        .from("/admin")
        .form([("urls", "test://playlist/PLalanaktion-test")])
        .await
        .assert_redirect_to("/admin");

    assert_eq!(Playlist::query().count().await?, 0);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Failed);
    assert_eq!(run.kind, ImportRunKind::Url);
    assert_eq!(ImportError::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn admin_import_playlists_queues_jobs(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fake_queue = queue::fake();

    app.post("/admin/playlists")
        .acting_as(&admin)
        .from("/admin")
        .form([("urls", "test://playlist/PLalanaktion-test")])
        .await
        .assert_redirect_to("/admin");

    fake_queue.assert_pushed_times::<ProcessPlaylistImport>(1);
    fake_queue.assert_pushed_where::<ProcessPlaylistImport>(|job| job.url == "test://playlist/PLalanaktion-test");
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Pending);
    assert_eq!(run.kind, ImportRunKind::Playlist);

    Ok(())
}

#[laravel::test]
async fn admin_import_channels_queues_a_job_with_the_form_flags(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fake_queue = queue::fake();

    app.post("/admin/channels")
        .acting_as(&admin)
        .from("/admin")
        .form([("url", "test://channel/UCV06EjOa5Ns4P5G7XeGBn1w"), ("videos", "true")])
        .await
        .assert_redirect_to("/admin");

    fake_queue.assert_pushed_times::<ProcessChannelImport>(1);
    fake_queue.assert_pushed_where::<ProcessChannelImport>(|job| {
        job.url == "test://channel/UCV06EjOa5Ns4P5G7XeGBn1w" && job.include_videos && !job.include_playlists
    });
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Pending);
    assert_eq!(run.kind, ImportRunKind::Channel);

    Ok(())
}

#[laravel::test]
async fn queued_playlist_import_job_runs_to_completion(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;

    app.post("/admin/playlists")
        .acting_as(&admin)
        .from("/admin")
        .form([("urls", "test://playlist/PLalanaktion-test")])
        .await
        .assert_redirect_to("/admin");

    // The test queue is sync: the dispatched job has already run.
    assert_eq!(Playlist::query().count().await?, 1);
    assert_eq!(Video::query().count().await?, 2);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);
    assert_eq!(run.items_imported, 3);

    Ok(())
}

#[laravel::test]
async fn queued_channel_import_job_runs_to_completion(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;

    app.post("/admin/channels")
        .acting_as(&admin)
        .from("/admin")
        .form([("url", "test://channel/UCV06EjOa5Ns4P5G7XeGBn1w"), ("videos", "true")])
        .await
        .assert_redirect_to("/admin");

    // The test queue is sync: the dispatched job has already run.
    assert_eq!(Channel::query().count().await?, 1);
    assert_eq!(Video::query().count().await?, 2);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);
    assert_eq!(run.items_imported, 3);

    Ok(())
}

#[laravel::test]
async fn admin_import_channels_rejects_a_video_url(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fake_queue = queue::fake();

    app.post("/admin/channels")
        .acting_as(&admin)
        .from("/admin")
        .form([("url", "test://video/3U8utWFgIpA")])
        .await
        .assert_redirect_to("/admin");

    fake_queue.assert_pushed_times::<ProcessChannelImport>(0);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Failed);
    assert_eq!(ImportError::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn missing_page_lists_only_videos_without_files(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let missing = fixture_video(&app).await?;
    let channel = Channel::factory().create().await?;
    let with_file = create!(Video::factory() {
        title: "Has A File",
        channel: &channel,
    })
    .await?;
    create!(VideoFile::factory() { video: &with_file }).await?;

    app.get("/admin/missing")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Missing")
        .has_count("videos.data", 1)
        .equals("videos.data.0.title", missing.title);

    Ok(())
}

#[laravel::test]
async fn missing_page_download_trigger_queues_a_download(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let video = fixture_video(&app).await?;
    let fake_queue = queue::fake();

    app.post(format!("/admin/missing/{}/download", video.uuid))
        .acting_as(&admin)
        .from("/admin/missing")
        .await
        .assert_redirect_to("/admin/missing");

    fake_queue.assert_pushed_times::<DownloadVideo>(1);
    fake_queue.assert_pushed_where::<DownloadVideo>(|job| job.video.uuid == video.uuid);
    let run = ImportRun::query()
        .filter(ImportRun::kind.eq(ImportRunKind::Download))
        .first()
        .await?
        .unwrap();
    assert_eq!(run.status, ImportRunStatus::Pending);

    // Once the video has a file, the trigger is a no-op, not a duplicate job.
    create!(VideoFile::factory() { video: &video }).await?;
    app.post(format!("/admin/missing/{}/download", video.uuid))
        .acting_as(&admin)
        .from("/admin/missing")
        .await
        .assert_redirect_to("/admin/missing");
    fake_queue.assert_pushed_times::<DownloadVideo>(1);

    Ok(())
}

#[laravel::test]
async fn missing_page_download_all_queues_every_missing_video(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let _first = fixture_video(&app).await?;
    app.command("import:url test://video/hlB1eoX40fU")
        .await
        .assert_successful();
    let fake_queue = queue::fake();

    app.post("/admin/missing/download-all")
        .acting_as(&admin)
        .from("/admin/missing")
        .await
        .assert_redirect_to("/admin/missing");

    fake_queue.assert_pushed_times::<DownloadVideo>(2);
    assert_eq!(
        ImportRun::query()
            .filter(ImportRun::kind.eq(ImportRunKind::Download))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn queue_page_shows_runs_and_errors(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let _run = create!(ImportRun::factory() {
        kind: ImportRunKind::Url,
        subject: "test://video/3U8utWFgIpA",
    })
    .await?;
    let _error = create!(ImportError::factory() {
        subject: "test://video/3U8utWFgIpA",
        reason: "Something broke.",
    })
    .await?;

    app.get("/admin/queue")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Queue")
        .has_count("runs.data", 1)
        .has_count("errors.data", 1)
        .has_count("stale_run_ids", 0);

    Ok(())
}

#[laravel::test]
async fn queue_retry_error_reimports_and_clears_the_error(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let error = create!(ImportError::factory() {
        subject: "test://video/3U8utWFgIpA",
        reason: "Something broke.",
    })
    .await?;

    app.post(format!("/admin/queue/errors/{}/retry", error.uuid))
        .acting_as(&admin)
        .from("/admin/queue")
        .await
        .assert_redirect_to("/admin/queue");

    assert_eq!(Video::query().count().await?, 1);
    assert_eq!(ImportError::query().count().await?, 0);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, ImportRunStatus::Done);

    Ok(())
}

#[laravel::test]
async fn queue_retry_run_reimports_a_failed_url_run(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let run = create!(ImportRun::factory() {
        kind: ImportRunKind::Url,
        source_type: Some(SourceType::Youtube),
        subject: "test://video/3U8utWFgIpA",
        status: ImportRunStatus::Failed,
    })
    .await?;

    app.post(format!("/admin/queue/runs/{}/retry", run.id))
        .acting_as(&admin)
        .from("/admin/queue")
        .await
        .assert_redirect_to("/admin/queue");

    assert_eq!(Video::query().count().await?, 1);
    assert_eq!(
        ImportRun::query()
            .filter(ImportRun::status.eq(ImportRunStatus::Done))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn queue_retry_download_run_with_a_gone_video_is_404(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let run = create!(ImportRun::factory() {
        kind: ImportRunKind::Download,
        source_type: Some(SourceType::Youtube),
        subject: "https://www.youtube.com/watch?v=3U8utWFgIpA",
        status: ImportRunStatus::Failed,
    })
    .await?;

    app.post(format!("/admin/queue/runs/{}/retry", run.id))
        .acting_as(&admin)
        .from("/admin/queue")
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn queue_retry_playlist_run_dispatches_its_job(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let fake_queue = queue::fake();
    let run = create!(ImportRun::factory() {
        kind: ImportRunKind::Playlist,
        source_type: Some(SourceType::Youtube),
        subject: "test://playlist/PLalanaktion-test",
        status: ImportRunStatus::Failed,
    })
    .await?;

    app.post(format!("/admin/queue/runs/{}/retry", run.id))
        .acting_as(&admin)
        .from("/admin/queue")
        .await
        .assert_redirect_to("/admin/queue");

    fake_queue.assert_pushed_times::<ProcessPlaylistImport>(1);

    Ok(())
}

#[laravel::test]
async fn queue_prune_removes_only_stale_pending_runs(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let video = fixture_video(&app).await?;
    // Orphaned: a download run for a video that no longer exists.
    let _orphan = create!(ImportRun::factory() {
        kind: ImportRunKind::Download,
        source_type: Some(SourceType::Youtube),
        subject: "https://www.youtube.com/watch?v=hlB1eoX40fU",
        status: ImportRunStatus::Pending,
    })
    .await?;
    // Live: a download run for a video that still exists, just dispatched.
    let _live = create!(ImportRun::factory() {
        kind: ImportRunKind::Download,
        source_type: Some(SourceType::Youtube),
        subject: "https://www.youtube.com/watch?v=3U8utWFgIpA",
        status: ImportRunStatus::Pending,
    })
    .await?;

    app.post("/admin/queue/prune")
        .acting_as(&admin)
        .from("/admin/queue")
        .await
        .assert_redirect_to("/admin/queue");

    assert_eq!(
        ImportRun::query()
            .filter(ImportRun::status.eq(ImportRunStatus::Pending))
            .count()
            .await?,
        1
    );
    let remaining = ImportRun::query()
        .filter(ImportRun::status.eq(ImportRunStatus::Pending))
        .first()
        .await?
        .unwrap();
    assert_eq!(
        remaining.subject,
        format!("https://www.youtube.com/watch?v={}", video.external_id)
    );

    Ok(())
}

#[laravel::test]
async fn queue_page_flags_an_orphaned_pending_run_as_stale(app: Application) -> laravel::Result<()> {
    let admin = admin_user().await?;
    let _orphan = create!(ImportRun::factory() {
        kind: ImportRunKind::Download,
        source_type: Some(SourceType::Youtube),
        subject: "https://www.youtube.com/watch?v=hlB1eoX40fU",
        status: ImportRunStatus::Pending,
    })
    .await?;

    app.get("/admin/queue")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Queue")
        .has_count("stale_run_ids", 1);

    Ok(())
}
