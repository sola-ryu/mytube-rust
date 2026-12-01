use laravel::db::AnyTransaction;

/// Final state of PHP migrations 2021_11_26 (create) and 2022_06_30
/// (size/width/height/duration). The cascade on `video_id` was added by
/// PHP only for non-SQLite databases (2022_08_20), so the spike keeps a
/// plain foreign key, matching PHP-on-SQLite.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("video_files", |table| {
            table.id();
            table.foreign_id("video_id").constrained();
            table.string("path").unique();
            table.string("mime_type");
            table.big_integer("size").nullable().unsigned();
            table.integer("width").nullable().unsigned();
            table.integer("height").nullable().unsigned();
            table.integer("duration").nullable().unsigned();
            table.timestamps();
        })
        .await
}
