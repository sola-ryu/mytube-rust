use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_favorite_playlists", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("playlist_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["user_id", "playlist_id"]);
        })
        .await
}
