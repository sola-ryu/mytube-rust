use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::SourceType;

/// One explicit table for import visibility — it replaces PHP's morph-based
/// `JobDetail`. The admin queue page reads this table, not the framework
/// `jobs` table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ImportRunKind {
    Url,
    Playlist,
    Channel,
    Filesystem,
    Download,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ImportRunStatus {
    Pending,
    Running,
    Done,
    Failed,
}

#[model]
pub struct ImportRun {
    pub id: i64,
    #[default]
    pub kind: ImportRunKind,
    pub source_type: Option<SourceType>,
    pub subject: String,
    #[default]
    pub status: ImportRunStatus,
    #[default]
    pub items_imported: i64,
    pub error: Option<String>,
    pub user_id: Option<i64>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ImportRun {
    /// A stable external reference for log lines and admin links.
    pub fn reference(&self) -> String {
        format!("import-run-{}", self.id)
    }
}

#[factory(ImportRun)]
pub struct ImportRunFactory;

impl ImportRunFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ImportRun> {
        create!(ImportRun {
            subject: format!("https://www.youtube.com/watch?v={}", laravel::str::random(11)),
            status: ImportRunStatus::Done,
            items_imported: fake.number(1..10),
            finished_at: laravel::now(),
        })
    }
}
