use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::SourceType;

/// A failed import, kept for the admin retry surface. `subject` is the URL
/// or filesystem path that failed, so `--retry` can find it again; `uuid`
/// is the internal key, never the source's id.
#[model]
pub struct ImportError {
    #[key]
    pub uuid: Uuid,
    #[default]
    pub source_type: SourceType,
    pub subject: String,
    pub reason: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(ImportError)]
pub struct ImportErrorFactory;

impl ImportErrorFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ImportError> {
        create!(ImportError {
            subject: format!("https://www.youtube.com/watch?v={}", laravel::str::random(11)),
            reason: fake.sentence(),
        })
    }
}
