use laravel::db::AnyTransaction;

/// The ideal schema (see `~/workspace/mytube-ideal-rust-plan.md` and
/// `IDEAL-NOTES.md`). Portable types and SQL only: nothing here locks the
/// app to SQLite — Postgres and MySQL must remain possible later, so the
/// JSON columns are read as text and parsed in Rust, and no database-only
/// functions are used in queries.
///
/// Identity rule: archive entities carry an internal `uuid` primary key
/// plus a `(source_type, external_id)` unique composite. External ids are
/// only unique within their source, so nothing keys off a bare external id.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("channels", |table| {
            table.uuid("uuid").primary();
            table
                .enumeration("source_type", ["youtube", "twitch", "twitter", "floatplane"])
                .default("youtube");
            table.string("external_id");
            table.string("title");
            table.text("description");
            table.string("custom_url").nullable();
            table.string("country").nullable();
            table.string("thumbnail_url").nullable();
            table.timestamp("published_at").nullable();
            table.json("metadata").nullable();
            table.timestamps();

            table.unique(["source_type", "external_id"]);
            table.index("source_type");
        })
        .await?;

    tx.schema()
        .create("videos", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("channel_id")
                .nullable()
                .references("channels")
                .column("uuid");
            table
                .enumeration("source_type", ["youtube", "twitch", "twitter", "floatplane"])
                .default("youtube");
            table.string("external_id");
            table.string("title");
            table.text("description");
            table
                .enumeration("visibility", ["public", "unlisted", "private"])
                .default("public");
            table.boolean("is_livestream").default(false);
            table.integer("duration").nullable();
            table.string("thumbnail_url").nullable();
            table.string("poster_url").nullable();
            table.timestamp("published_at").nullable();
            table.json("metadata").nullable();
            table.timestamps();

            table.unique(["source_type", "external_id"]);
            table.index("source_type");
            table.index("published_at");
        })
        .await?;

    tx.schema()
        .create("playlists", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("channel_id")
                .nullable()
                .references("channels")
                .column("uuid");
            table
                .enumeration("source_type", ["youtube", "twitch", "twitter", "floatplane"])
                .default("youtube");
            table.string("external_id");
            table.string("title");
            table.text("description");
            table.json("metadata").nullable();
            table.timestamps();

            table.unique(["source_type", "external_id"]);
            table.index("source_type");
        })
        .await?;

    tx.schema()
        .create("playlist_items", |table| {
            table.id();
            table
                .foreign_uuid("playlist_id")
                .nullable()
                .references("playlists")
                .column("uuid");
            table
                .foreign_uuid("video_id")
                .nullable()
                .references("videos")
                .column("uuid");
            table.uuid("uuid").nullable().unique();
            table.integer("position").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("video_files", |table| {
            table.id();
            table.foreign_uuid("video_id").references("videos").column("uuid");
            table.string("path").unique();
            table.string("mime_type");
            table.big_integer("size").nullable();
            table.integer("width").nullable();
            table.integer("height").nullable();
            table.integer("duration").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("import_runs", |table| {
            table.id();
            table
                .enumeration("kind", ["url", "playlist", "channel", "filesystem", "download"])
                .default("url");
            table
                .enumeration("source_type", ["youtube", "twitch", "twitter", "floatplane"])
                .nullable();
            table.string("subject");
            table
                .enumeration("status", ["pending", "running", "done", "failed"])
                .default("pending");
            table.integer("items_imported").default(0);
            table.text("error").nullable();
            table.foreign_id("user_id").nullable().constrained();
            table.timestamp("finished_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("import_errors", |table| {
            table.uuid("uuid").primary();
            table
                .enumeration("source_type", ["youtube", "twitch", "twitter", "floatplane"])
                .default("youtube");
            table.string("subject");
            table.text("reason");
            table.timestamps();

            table.unique(["source_type", "subject"]);
        })
        .await?;

    tx.schema()
        .create("user_favorite_videos", |table| {
            table.foreign_id("user_id").constrained();
            table.foreign_uuid("video_id").references("videos").column("uuid");
            table.timestamps();

            table.primary(["user_id", "video_id"]);
        })
        .await?;

    tx.schema()
        .create("user_favorite_channels", |table| {
            table.foreign_id("user_id").constrained();
            table
                .foreign_uuid("channel_id")
                .references("channels")
                .column("uuid");
            table.timestamps();

            table.primary(["user_id", "channel_id"]);
        })
        .await?;

    tx.schema()
        .create("user_favorite_playlists", |table| {
            table.foreign_id("user_id").constrained();
            table
                .foreign_uuid("playlist_id")
                .references("playlists")
                .column("uuid");
            table.timestamps();

            table.primary(["user_id", "playlist_id"]);
        })
        .await
}
