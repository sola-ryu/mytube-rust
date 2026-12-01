use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_favorite_videos", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("video_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["user_id", "video_id"]);
        })
        .await
}
