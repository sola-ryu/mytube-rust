//! `ProcessPlaylistImport`: import one playlist URL on the default queue.
//!
//! Mirrors PHP's `ProcessPlaylistImport` job: the admin form dispatches
//! it per playlist URL (a playlist import enumerates entries over the
//! network, so it never runs inline in a request). The run is created
//! `Pending` at dispatch so the queue page shows it immediately; a
//! failure is recorded as an [`ImportError`] and the run marked `Failed`,
//! and the job retries up to 3 times with backoff — a transient
//! YouTube bot-gate rides through the same way downloads do.

use laravel::config::Section;
use laravel::model::update;
use laravel::queue::{Attempt, Queueable, job};

use crate::config::mytube::MyTube;
use crate::import::engine::ImportOutcome;
use crate::import::{self, engine};
use crate::models::{ImportRun, ImportRunKind, ImportRunStatus, SourceType};

#[derive(Queueable)]
pub struct ProcessPlaylistImport {
    pub run_id: i64,
    pub url: String,
}

impl ProcessPlaylistImport {
    /// Create the `Pending` [`ImportRun`] and dispatch this job onto the
    /// default queue.
    pub async fn queue(url: String, source_type: Option<SourceType>) -> laravel::Result<i64> {
        let run = engine::create_pending_run(ImportRunKind::Playlist, source_type, &url).await?;
        let _ = ProcessPlaylistImport { run_id: run.id, url }.dispatch().await?;
        Ok(run.id)
    }
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()], timeout = 1.hours())]
impl ProcessPlaylistImport {
    async fn handle(self, _attempt: &Attempt, config: Section<MyTube>) -> laravel::Result<()> {
        let Some(mut run) = ImportRun::query().filter(ImportRun::id.eq(self.run_id)).first().await? else {
            return Ok(());
        };
        engine::mark_running(&mut run).await?;
        let registry = import::registry(&config);
        match engine::import_playlist_url(&registry, &self.url, true).await {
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
