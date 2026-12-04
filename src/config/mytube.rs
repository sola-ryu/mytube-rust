use laravel::config::Section;

/// MyTube-specific settings: the yt-dlp binary path and the video-file URL
/// mapping carried over from the PHP app's `config/app.php` and
/// `config/filesystems.php`.
#[derive(Debug, Clone, Section)]
pub struct MyTube {
    /// Whether robots.txt allows crawling (`ALLOW_ROBOTS`, default true).
    #[env("ALLOW_ROBOTS", default = true)]
    pub robots: bool,

    /// How the watch page serves local files (`VIDEO_FILE_PLAYBACK`,
    /// default `proxy`): `proxy` streams through the `/stream/{uuid}`
    /// endpoint with HTTP Range support; `direct` links straight to the
    /// prefix-mapped URL (the deployment's web server serves the files).
    #[env("VIDEO_FILE_PLAYBACK", default = "proxy")]
    pub playback_mode: String,

    /// Path to the yt-dlp binary (`YTDL_PATH`, default `yt-dlp` on PATH).
    #[env("YTDL_PATH", default = "yt-dlp")]
    pub ytdl_path: String,

    /// Download directory for `download:missing` (`YTDL_DOWNLOAD_DIR`,
    /// default `storage/app/videos`).
    #[env("YTDL_DOWNLOAD_DIR", default = "storage/app/videos")]
    pub download_dir: String,

    /// Filesystem prefixes mapped, in order, to URL prefixes for video
    /// files (`VIDEO_FILE_FILESYSTEM_PREFIXES`, comma-separated).
    #[env("VIDEO_FILE_FILESYSTEM_PREFIXES", separator = ",")]
    pub video_file_filesystem_prefixes: Vec<String>,

    /// URL prefixes paired with `VIDEO_FILE_FILESYSTEM_PREFIXES`
    /// (`VIDEO_FILE_URL_PREFIXES`, comma-separated).
    #[env("VIDEO_FILE_URL_PREFIXES", separator = ",")]
    pub video_file_url_prefixes: Vec<String>,

    /// Reverse proxies whose `X-Forwarded-*` headers the app trusts
    /// (`TRUSTED_PROXIES`, comma-separated). Behind a proxy that
    /// terminates TLS, the proxy is the only thing that knows the
    /// request came in over HTTPS — without trusting it, generated
    /// links (and `request.ip()`) use the proxy's plain-HTTP
    /// connection instead. Default `172.16.0.0/12,10.0.0.0/8` — the
    /// standard Docker bridge ranges, so a Traefik container on a
    /// Docker network works with no configuration. Entries are IP
    /// addresses, CIDR networks, or `*` for any proxy; an entry that
    /// isn't one of those refuses to boot.
    #[env(
        "TRUSTED_PROXIES",
        separator = ",",
        default = vec!["172.16.0.0/12".to_owned(), "10.0.0.0/8".to_owned()]
    )]
    pub trusted_proxies: Vec<String>,

    /// Cron expression for the periodic playlist refresh
    /// (`SCHEDULE_PLAYLIST_REFRESH`, default empty = off). When set, the
    /// scheduler runs `import:refresh-playlists` on that cadence — e.g.
    /// `0 3 * * *` for daily at 03:00 UTC.
    #[env("SCHEDULE_PLAYLIST_REFRESH", default = "")]
    pub schedule_playlist_refresh: String,

    /// Cron expression for the periodic missing-file scan
    /// (`SCHEDULE_DELETE_MISSING`, default empty = off). When set, the
    /// scheduler runs `import:delete-missing` on that cadence — e.g.
    /// `0 4 * * 0` for weekly on Sunday at 04:00 UTC.
    #[env("SCHEDULE_DELETE_MISSING", default = "")]
    pub schedule_delete_missing: String,
}

impl MyTube {
    /// Whether the watch page links straight to the prefix-mapped file URL
    /// instead of proxying through `/stream/{uuid}`.
    pub fn playback_is_direct(&self) -> bool {
        self.playback_mode.eq_ignore_ascii_case("direct")
    }
}
