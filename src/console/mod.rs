mod download;
mod import;
mod inspire;
mod maintenance;
mod user;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
}
