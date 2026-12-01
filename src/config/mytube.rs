use laravel::config::Section;

/// MyTube-specific settings, mirroring the PHP app's `config/app.php` and
/// `config/filesystems.php` video-file URL mapping.
#[derive(Debug, Clone, Section)]
pub struct MyTube {
    /// Whether robots.txt allows crawling (`ALLOW_ROBOTS`, default true).
    #[env("ALLOW_ROBOTS", default = true)]
    pub robots: bool,

    /// Whether to embed third-party players when a video has no local file
    /// (`EMBED_MISSING`, default false).
    #[env("EMBED_MISSING", default = false)]
    pub embed: bool,

    /// Filesystem prefixes mapped, in order, to URL prefixes for video
    /// files (`VIDEO_FILE_FILESYSTEM_PREFIXES`, comma-separated).
    #[env("VIDEO_FILE_FILESYSTEM_PREFIXES", separator = ",")]
    pub video_file_filesystem_prefixes: Vec<String>,

    /// URL prefixes paired with `VIDEO_FILE_FILESYSTEM_PREFIXES`
    /// (`VIDEO_FILE_URL_PREFIXES`, comma-separated).
    #[env("VIDEO_FILE_URL_PREFIXES", separator = ",")]
    pub video_file_url_prefixes: Vec<String>,
}
