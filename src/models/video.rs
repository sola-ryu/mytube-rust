use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::search::Searchable;
use laravel::time::Timestamp;

use crate::models::{Channel, Playlist, User, VideoFile};

#[model(searchable, route_key = "uuid")]
pub struct Video {
    pub id: i64,
    #[search(filterable)]
    pub channel_id: i64,
    pub uuid: String,
    #[search]
    pub title: String,
    #[search]
    pub description: String,
    #[default]
    #[search(text, filterable)]
    pub source_type: String,
    #[default]
    pub source_visibility: String,
    #[default]
    pub is_livestream: bool,
    pub duration: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub poster_url: Option<String>,
    #[search(filterable, sortable)]
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub channel: BelongsTo<Channel>,
    #[has_many]
    pub files: HasMany<VideoFile>,
    #[belongs_to_many(
        table = "playlist_items",
        foreign_join_key = "video_id",
        related_join_key = "playlist_id"
    )]
    pub playlists: BelongsToMany<Playlist>,
    #[belongs_to_many(
        table = "user_favorite_videos",
        foreign_join_key = "video_id",
        related_join_key = "user_id"
    )]
    pub favorite_users: BelongsToMany<User>,
}

impl Searchable for Video {}

impl Video {
    /// The first item of each playlist this video belongs to is not modelled
    /// here; see `Playlist::first_item`.
    pub fn source_link(&self, channel: &Channel) -> Option<String> {
        source_link(&self.source_type, &self.uuid, channel)
    }
}

/// Public URL of a video on its source platform, mirroring the PHP
/// `Source` implementations (`App\Sources\{YouTube,Twitch,Twitter,
/// Floatplane}Source::videoLink`). Unknown types have no link.
pub fn source_link(source_type: &str, uuid: &str, channel: &Channel) -> Option<String> {
    video_source_link_for(source_type, uuid, channel.custom_url.as_deref())
}

/// Same as [`source_link`], from plain fields, so templates can compute it
/// from a serialized video value (only a Twitter link needs the channel).
pub fn video_source_link_for(source_type: &str, uuid: &str, channel_custom_url: Option<&str>) -> Option<String> {
    match source_type {
        "youtube" => Some(format!("https://www.youtube.com/watch?v={uuid}")),
        "twitch" => Some(format!("https://www.twitch.tv/videos/{}", uuid.trim_start_matches('v'))),
        "twitter" => channel_custom_url.map(|custom_url| format!("https://twitter.com/{custom_url}/status/{uuid}")),
        "floatplane" => Some(format!("https://www.floatplane.com/post/{uuid}")),
        _ => None,
    }
}

/// Embed HTML for a video with no local files, mirroring the PHP
/// `Source::embedHtml` implementations. Only rendered when
/// `EMBED_MISSING` is on (see `videos::show`).
pub fn embed_html(video: &Video, channel: &Channel, host: &str) -> Option<String> {
    match video.source_type.as_str() {
        "youtube" => Some(format!(
            "<iframe src=\"https://www.youtube.com/embed/{}\" allowfullscreen></iframe>",
            video.uuid
        )),
        "twitch" => Some(format!(
            "<iframe src=\"https://player.twitch.tv/?video={}&parent={}\" allowfullscreen></iframe>",
            video.uuid, host
        )),
        "twitter" => Some(format!(
            "<blockquote class=\"twitter-tweet\"><p>{}</p><a href=\"{}\">Watch on Twitter</a></blockquote><script async src=\"https://platform.twitter.com/widgets.js\"></script>",
            video.description,
            source_link("twitter", &video.uuid, channel).unwrap_or_default()
        )),
        _ => None,
    }
}

#[factory(Video)]
pub struct VideoFactory;

impl VideoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Video> {
        let uuid = laravel::str::random(11);
        create!(Video {
            channel: Channel::factory(),
            uuid: uuid.clone(),
            title: fake.sentence(),
            description: fake.paragraph(),
            source_type: "youtube",
            source_visibility: fake.pick(&["public", "public", "unlisted", "private"]).to_string(),
            thumbnail_url: format!("https://picsum.photos/seed/{uuid}/640/480"),
            poster_url: format!("https://picsum.photos/seed/{uuid}/1280/720"),
            published_at: laravel::now(),
        })
    }
}
