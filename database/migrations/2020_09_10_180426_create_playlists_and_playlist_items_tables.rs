use laravel::db::AnyTransaction;

/// Final state of PHP migration 2020_09_10 (create) plus 2021_04_13
/// (playlists.published_at index). Foreign keys are plain (no cascade):
/// PHP added cascades on `playlist_items.playlist_id` only for non-SQLite
/// databases (2022_08_20).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("playlists", |table| {
            table.id();
            table.foreign_id("channel_id").nullable().constrained();
            table.string("uuid").unique();
            table.string("title");
            table.text("description");
            table.timestamp("published_at");
            table.timestamps();

            table.index("published_at");
        })
        .await?;

    tx.schema()
        .create("playlist_items", |table| {
            table.id();
            table.foreign_id("playlist_id").nullable().constrained();
            table.foreign_id("video_id").nullable().constrained();
            table.string("uuid").nullable().unique();
            table.integer("position").unsigned();
            table.timestamps();
        })
        .await
}
