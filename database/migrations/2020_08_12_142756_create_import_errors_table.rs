use laravel::db::AnyTransaction;

/// Final state of PHP migrations 2020_08_12 (create), 2020_12_03 (reason),
/// 2021_07_18 (reason string -> text).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("import_errors", |table| {
            table.id();
            table.string("uuid");
            table.string("file_path").nullable();
            table.string("type").default("youtube");
            table.text("reason").nullable();
            table.timestamps();
        })
        .await
}
