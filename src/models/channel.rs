use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::search::Searchable;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Playlist, SourceType, User, Video};

#[model(searchable)]
pub struct Channel {
    #[key]
    pub uuid: Uuid,
    #[default]
    pub source_type: SourceType,
    pub external_id: String,
    #[search]
    pub title: String,
    #[search]
    pub description: String,
    pub custom_url: Option<String>,
    pub country: Option<String>,
    pub thumbnail_url: Option<String>,
    #[search(sortable)]
    pub published_at: Option<Timestamp>,
    /// Raw source JSON — never sent to a page (Phase 5): only the derived
    /// columns travel in Inertia props. Still read server-side by
    /// `source_link` (the `username` key).
    #[serde(skip_serializing)]
    pub metadata: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub videos: HasMany<Video>,
    #[has_many]
    pub playlists: HasMany<Playlist>,
    #[belongs_to_many(
        table = "user_favorite_channels",
        foreign_join_key = "channel_id",
        related_join_key = "user_id"
    )]
    pub favorite_users: BelongsToMany<User>,
}

impl Searchable for Channel {}

impl Channel {
    /// Display name of the channel's source.
    pub fn display_name(&self) -> &'static str {
        self.source_type.display_name()
    }

    /// Public URL of the channel on its source platform.
    pub fn source_link(&self) -> Option<String> {
        let username = self
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("username"))
            .and_then(|username| username.as_str());
        self.source_type
            .channel_link(&self.external_id, self.custom_url.as_deref(), username)
    }

    /// Whether this channel's source supports playlists. YouTube and Twitch
    /// do; Twitter and Floatplane don't.
    pub fn supports_playlists(&self) -> bool {
        matches!(self.source_type, SourceType::Youtube | SourceType::Twitch)
    }
}

#[factory(Channel)]
pub struct ChannelFactory;

impl ChannelFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Channel> {
        let external_id = laravel::str::random(11);
        create!(Channel {
            external_id: external_id.clone(),
            title: fake.name(),
            description: fake.paragraph(),
            custom_url: fake.user_name(),
            country: fake.country_code(),
            published_at: laravel::now(),
        })
    }
}
