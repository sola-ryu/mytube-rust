//! Scheduled maintenance (Phase 5): the two opt-in tasks appear in
//! `schedule:list` only when their cron env var is set, and the schedule
//! is empty by default — the scheduler must never run maintenance an
//! operator did not ask for.

use laravel::testing::prelude::*;

fn app_with_schedule() -> Application {
    app::testing::configure()
        .with_envs([
            ("SCHEDULE_PLAYLIST_REFRESH", "0 3 * * *"),
            ("SCHEDULE_DELETE_MISSING", "0 4 * * 0"),
        ])
        .create()
}

#[laravel::test(app = app_with_schedule)]
async fn scheduled_tasks_appear_when_their_env_vars_are_set(app: Application) -> laravel::Result<()> {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("import:refresh-playlists")
        .assert_output_contains("import:delete-missing");
    Ok(())
}

#[laravel::test]
async fn schedule_is_empty_by_default(app: Application) -> laravel::Result<()> {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_missing("import:refresh-playlists")
        .assert_output_missing("import:delete-missing");
    Ok(())
}
