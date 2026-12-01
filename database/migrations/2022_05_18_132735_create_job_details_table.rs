use laravel::db::AnyTransaction;

/// PHP migration 2022_05_18. `morphs("model")` adds `model_type` +
/// `model_id` (+ index); the `JobDetail::model()` MorphTo relation reads
/// them. (Phase 1 does not use job details; the table exists for parity.)
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("job_details", |table| {
            table.id();
            table.string("type");
            table.morphs("model");
            table.json("data").nullable();
            table.timestamps();
        })
        .await
}
