mod download;
mod import;
mod maintenance;
mod thumbs;
mod user;

use laravel::config::Config;
use laravel::schedule::{self, Schedule};

use crate::config::mytube::MyTube;

/// Periodic maintenance (Phase 5, plan item 2): off by default — each
/// task runs only when its env var holds a cron expression (see
/// `.env.example`). The scheduler itself runs as the `schedule:work`
/// service in compose, or one cron entry running `schedule:run` every
/// minute on a bare server. PHP scheduled nothing, so both tasks are new:
/// the generalized playlist refresh and the missing-file scan.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let mytube = config.section::<MyTube>();
    if !mytube.schedule_playlist_refresh.is_empty() {
        schedule
            .command("import:refresh-playlists")
            .cron(&mytube.schedule_playlist_refresh);
    }
    if !mytube.schedule_delete_missing.is_empty() {
        schedule
            .command("import:delete-missing")
            .cron(&mytube.schedule_delete_missing);
    }
}
