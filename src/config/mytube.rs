use laravel::config::Section;

/// MyTube-specific settings: the yt-dlp binary path and the video-file URL
/// mapping carried over from the PHP app's `config/app.php` and
/// `config/filesystems.php`.
#[derive(Debug, Clone, Section)]
pub struct MyTube {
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
}
