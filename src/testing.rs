use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

/// Test databases are in-memory SQLite, not the file database.
///
/// `refresh_database` borrows numbered copies ("slots") of a file-backed
/// SQLite database, and two test boots racing on the same slot file
/// deadlock the `DELETE FROM refreshed_database` claim: the SQLite
/// database is locked by another connection's write, and the busy timeout
/// passes. It failed 4/4 CI runs (and locally at `-j 8
/// -- --test-threads=8`) while passing at default parallelism — a timing
/// race, not a bad test. An in-memory database has no slot: each pool gets
/// its own database and migrates it at boot, so parallel boots cannot
/// share a file at all. Same engine, same migrations, no test weakened.
pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("APP_NAME", "MyTube"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            // The test environment maps `/storage/Videos` to a public URL
            // (see `tests/video_file_url.rs`).
            ("VIDEO_FILE_FILESYSTEM_PREFIXES", "/storage/Videos"),
            ("VIDEO_FILE_URL_PREFIXES", "https://videos.example.com/~user/videos/"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
