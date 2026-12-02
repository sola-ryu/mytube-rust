use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Playlist, Video};

#[model]
pub struct PlaylistItem {
    pub id: i64,
    pub playlist_id: Option<Uuid>,
    pub video_id: Option<Uuid>,
    pub uuid: Option<String>,
    #[default]
    pub position: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub playlist: BelongsTo<Option<Playlist>>,
    #[belongs_to]
    pub video: BelongsTo<Option<Video>>,
}

#[factory(PlaylistItem)]
pub struct PlaylistItemFactory;

impl PlaylistItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PlaylistItem> {
        create!(PlaylistItem {
            playlist: Playlist::factory(),
            video: Video::factory(),
            uuid: laravel::str::random(30),
            position: fake.number(0..100),
        })
    }
}
