use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::search::Searchable;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Channel, Playlist, SourceType, User, VideoFile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Unlisted,
    Private,
}

#[model(searchable)]
pub struct Video {
    #[key]
    pub uuid: Uuid,
    #[search(filterable)]
    pub channel_id: Option<Uuid>,
    #[default]
    pub source_type: SourceType,
    pub external_id: String,
    #[search]
    pub title: String,
    #[search]
    pub description: String,
    #[default]
    pub visibility: Visibility,
    #[default]
    pub is_livestream: bool,
    pub duration: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub poster_url: Option<String>,
    #[search(filterable, sortable)]
    pub published_at: Option<Timestamp>,
    /// Raw yt-dlp JSON — the database source of truth, never sent to a
    /// page: the Inertia props carry only the derived columns (Phase 5).
    #[serde(skip_serializing)]
    pub metadata: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub channel: BelongsTo<Option<Channel>>,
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
    /// Public URL of the video on its source platform.
    pub fn source_link(&self, channel: &Channel) -> Option<String> {
        self.source_type
            .video_link(&self.external_id, channel.custom_url.as_deref())
    }

    /// Embed URL for the remote player, used only when the archive holds no
    /// local file — and always labelled as an external embed on the page,
    /// never a silent fallback (see IDEAL-NOTES.md, UI lessons). YouTube
    /// and Twitch only; other sources have no embeddable player.
    pub fn embed_url(&self, host: &str) -> Option<String> {
        match self.source_type {
            SourceType::Youtube => Some(format!("https://www.youtube.com/embed/{}", self.external_id)),
            SourceType::Twitch => Some(format!(
                "https://player.twitch.tv/?video={}&parent={host}",
                self.external_id.trim_start_matches('v')
            )),
            _ => None,
        }
    }
}

#[factory(Video)]
pub struct VideoFactory;

impl VideoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Video> {
        create!(Video {
            channel: Channel::factory(),
            external_id: laravel::str::random(11),
            title: fake.sentence(),
            description: fake.paragraph(),
            duration: fake.number(60..3600),
            published_at: laravel::now(),
        })
    }
}
