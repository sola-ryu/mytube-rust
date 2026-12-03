use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::search::Searchable;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Channel, PlaylistItem, SourceType, User, Video};

#[model(searchable)]
pub struct Playlist {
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
    /// Raw source JSON — never sent to a page (Phase 5): only the derived
    /// columns travel in Inertia props.
    #[serde(skip_serializing)]
    pub metadata: Option<serde_json::Value>,
    #[search(sortable)]
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub channel: BelongsTo<Option<Channel>>,
    #[has_many]
    pub items: HasMany<PlaylistItem>,
    /// PHP `Playlist::firstItem()`: the item with the smallest `position`.
    #[has_one(of_many(PlaylistItem::position, min))]
    pub first_item: HasOne<Option<PlaylistItem>>,
    #[belongs_to_many(
        table = "playlist_items",
        foreign_join_key = "playlist_id",
        related_join_key = "video_id"
    )]
    pub videos: BelongsToMany<Video>,
    #[belongs_to_many(
        table = "user_favorite_playlists",
        foreign_join_key = "playlist_id",
        related_join_key = "user_id"
    )]
    pub favorite_users: BelongsToMany<User>,
}

impl Searchable for Playlist {}

impl Playlist {
    /// Public URL of the playlist on its source platform (PHP
    /// `Source::playlistLink`). Twitter/Floatplane have none.
    pub fn source_link(&self) -> Option<String> {
        match self.source_type {
            SourceType::Youtube => Some(format!("https://www.youtube.com/playlist?list={}", self.external_id)),
            SourceType::Twitch => Some(format!("https://www.twitch.tv/collections/{}", self.external_id)),
            _ => None,
        }
    }
}

#[factory(Playlist)]
pub struct PlaylistFactory;

impl PlaylistFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Playlist> {
        create!(Playlist {
            channel: Channel::factory(),
            external_id: laravel::str::random(18),
            title: fake.sentence(),
            description: fake.paragraph(),
        })
    }
}
