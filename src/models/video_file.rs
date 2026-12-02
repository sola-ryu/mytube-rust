use laravel::config::Section;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::config::mytube::MyTube;
use crate::models::Video;

#[model]
pub struct VideoFile {
    pub id: i64,
    pub video_id: Uuid,
    pub path: String,
    pub mime_type: String,
    pub size: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub video: BelongsTo<Video>,
}

impl VideoFile {
    /// Public URL for this file, mirroring PHP `VideoFile::url()`.
    ///
    /// The first matching `VIDEO_FILE_FILESYSTEM_PREFIXES` entry wins and
    /// its paired `VIDEO_FILE_URL_PREFIXES` entry replaces the prefix.
    /// Prefix mappings only — no symlink fallback, so a path with no
    /// matching prefix has no URL (`None`) instead of the PHP
    /// `/storage/videos/{sha1...}` path.
    pub fn url(&self, config: &Section<MyTube>) -> Option<String> {
        video_file_url(&self.path, config)
    }
}

/// Public URL for a file path under the prefix mappings. The free function
/// exists so the import engine can map a sidecar thumbnail path without
/// constructing a `VideoFile` first.
pub fn video_file_url(path: &str, config: &Section<MyTube>) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let path = path.replace('\\', "/");
    for (filesystem_prefix, url_prefix) in config
        .video_file_filesystem_prefixes
        .iter()
        .zip(config.video_file_url_prefixes.iter())
    {
        let filesystem_prefix = filesystem_prefix.trim_end_matches('/');
        if filesystem_prefix.is_empty() {
            continue;
        }
        if let Some(relative) = path.strip_prefix(filesystem_prefix) {
            let relative = relative.trim_start_matches('/');
            let url_prefix = url_prefix.trim_end_matches('/');
            return Some(format!("{url_prefix}/{relative}"));
        }
    }
    None
}

#[factory(VideoFile)]
pub struct VideoFileFactory;

impl VideoFileFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<VideoFile> {
        create!(VideoFile {
            video: Video::factory(),
            path: format!("/storage/Videos/{}.mp4", laravel::str::random(12)),
            mime_type: "video/mp4",
            size: fake.number(1_000_000..500_000_000),
            width: 1920,
            height: 1080,
            duration: fake.number(60..3600),
        })
    }
}
