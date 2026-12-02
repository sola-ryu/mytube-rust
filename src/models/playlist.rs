use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::search::Searchable;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Channel, PlaylistItem, SourceType, User, Video};

#[model(searchable)]
pub struct Playlist {
    #[key]
    pub uuid: Uuid,
    pub channel_id: Option<Uuid>,
    #[default]
    pub source_type: SourceType,
    pub external_id: String,
    #[search]
    pub title: String,
    #[search]
    pub description: String,
    pub metadata: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub channel: BelongsTo<Option<Channel>>,
    #[has_many]
    pub items: HasMany<PlaylistItem>,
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
