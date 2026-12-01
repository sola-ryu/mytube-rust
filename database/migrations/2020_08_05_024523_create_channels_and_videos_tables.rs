use laravel::db::AnyTransaction;

/// Final state of PHP migrations 2020_08_05 (create), 2020_12_21 (published_at
/// fix, MySQL-only), 2020_12_25 (channel images), 2021_01_20 (source
/// visibility), 2021_01_30 (source type), 2021_02_03 (is_livestream),
/// 2021_04_13 (indexes), 2022_07_29 (videos.channel_id NOT NULL),
/// 2022_08_18 (video duration), 2023_01_04 (channel metadata).
/// `videos.file_path` was dropped 2021-11-26 (moved to `video_files`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("channels", |table| {
            table.id();
            table.string("uuid").unique();
            table.string("title");
            table.text("description");
            table.string("custom_url").nullable();
            table.string("country").nullable();
            table.string("type").default("youtube");
            table.timestamp("published_at").nullable();
            table.string("image_url").nullable();
            table.string("image_url_lg").nullable();
            table.json("metadata").nullable();
            table.timestamps();

            table.index("type");
            table.index("published_at");
        })
        .await?;

    tx.schema()
        .create("videos", |table| {
            table.id();
            table.foreign_id("channel_id").constrained();
            table.string("uuid").unique();
            table.string("title");
            table.text("description");
            table.string("source_type").default("youtube");
            table.string("source_visibility").length(20).default("public");
            table.boolean("is_livestream").default(false);
            table.integer("duration").nullable().unsigned();
            table.string("thumbnail_url").nullable();
            table.string("poster_url").nullable();
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.index("source_type");
            table.index("published_at");
        })
        .await
}
