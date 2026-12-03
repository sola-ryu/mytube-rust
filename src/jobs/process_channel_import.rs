//! `ProcessChannelImport`: import one channel URL on the default queue.
//!
//! Mirrors PHP's `ProcessChannelImport` job: the admin form dispatches
//! it per channel URL (a channel import enumerates the uploads playlist
//! over the network, so it never runs inline in a request). The run is
//! created `Pending` at dispatch so the queue page shows it immediately;
//! a failure is recorded as an [`ImportError`] and the run marked
//! `Failed`, and the job retries up to 3 times with backoff — a transient
//! YouTube bot-gate rides through the same way downloads do.
//!
//! The `videos` / `playlists` flags are the admin form's checkboxes:
//! import the channel's videos, its playlists, or just the channel row
//! when neither is set (PHP's form defaulted both off).

use laravel::config::Section;
use laravel::model::update;
use laravel::queue::{Attempt, Queueable, job};

use crate::config::mytube::MyTube;
use crate::import::engine::ImportOutcome;
use crate::import::{self, engine};
use crate::models::{ImportRun, ImportRunKind, ImportRunStatus, SourceType};

#[derive(Queueable)]
pub struct ProcessChannelImport {
    pub run_id: i64,
    pub url: String,
    pub include_videos: bool,
    pub include_playlists: bool,
}

impl ProcessChannelImport {
    /// Create the `Pending` [`ImportRun`] and dispatch this job onto the
    /// default queue.
    pub async fn queue(
        url: String,
        source_type: Option<SourceType>,
        include_videos: bool,
        include_playlists: bool,
    ) -> laravel::Result<i64> {
        let run = engine::create_pending_run(ImportRunKind::Channel, source_type, &url).await?;
        let _ = ProcessChannelImport {
            run_id: run.id,
            url,
            include_videos,
            include_playlists,
        }
        .dispatch()
        .await?;
        Ok(run.id)
    }
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()], timeout = 1.hours())]
impl ProcessChannelImport {
    async fn handle(self, _attempt: &Attempt, config: Section<MyTube>) -> laravel::Result<()> {
        let Some(mut run) = ImportRun::query().filter(ImportRun::id.eq(self.run_id)).first().await? else {
            return Ok(());
        };
        engine::mark_running(&mut run).await?;
        let registry = import::registry(&config);
        match engine::import_channel_url(&registry, &self.url, self.include_videos, self.include_playlists).await {
            Ok(outcome) => {
                engine::finish_run(&mut run, &outcome).await?;
                Ok(())
            }
            Err(e) => {
                if let Some(source_type) = run.source_type {
                    engine::record_error(source_type, &self.url, &e.to_string()).await?;
                }
                engine::finish_run(
                    &mut run,
                    &ImportOutcome {
                        items_imported: 0,
                        errors: 1,
                    },
                )
                .await?;
                Err(e)
            }
        }
    }

    /// Backstop for cancellations (e.g. the 1h timeout killing `handle`
    /// mid-import): `handle` never got to record the failure, so mark the
    /// run `Failed` with the real error. A no-op when `handle` already
    /// finished the run.
    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let Some(mut run) = ImportRun::query().filter(ImportRun::id.eq(self.run_id)).first().await? else {
            return Ok(());
        };
        if run.status == ImportRunStatus::Running {
            update!(run {
                status: ImportRunStatus::Failed,
                error: Some(error.to_string()),
                finished_at: laravel::now(),
            })
            .await?;
        }
        Ok(())
    }
}
