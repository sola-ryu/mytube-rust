use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::search::Searchable;
use laravel::time::Timestamp;

use crate::models::{Channel, PlaylistItem};

#[model(searchable, route_key = "uuid")]
pub struct Playlist {
    pub id: i64,
    #[search(filterable)]
    pub channel_id: Option<i64>,
    pub uuid: String,
    #[search]
    pub title: String,
    #[search]
    pub description: String,
    #[search(filterable, sortable)]
    pub published_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub channel: BelongsTo<Option<Channel>>,
    #[has_many]
    pub items: HasMany<PlaylistItem>,
    /// PHP `Playlist::firstItem()`: the item with the smallest `position`.
    #[has_one(of_many(PlaylistItem::position, min))]
    pub first_item: HasOne<Option<PlaylistItem>>,
}

impl Searchable for Playlist {}

impl Playlist {
    /// Total duration in seconds of each playlist's videos (PHP
    /// `Playlist::scopeWithDuration`: subquery summing `videos.duration`
    /// over the playlist's items), keyed by playlist id.
    pub async fn durations_for(ids: &[i64]) -> laravel::Result<std::collections::HashMap<i64, i64>> {
        use std::collections::HashMap;

        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = db::query!(
            "SELECT playlist_items.playlist_id AS playlist_id, SUM(videos.duration) AS total \
             FROM playlist_items JOIN videos ON videos.id = playlist_items.video_id \
             WHERE playlist_items.playlist_id IN ({...ids}) \
             GROUP BY playlist_items.playlist_id"
        )
        .select()
        .await?;

        let mut durations = HashMap::new();
        for row in rows {
            let playlist_id: i64 = row.try_get("playlist_id")?;
            let total: Option<i64> = row.try_get("total")?;
            durations.insert(playlist_id, total.unwrap_or(0));
        }
        Ok(durations)
    }

    /// Public URL of the playlist on its source platform (PHP
    /// `Source::playlistLink`). Twitter/Floatplane have none.
    pub fn source_link(&self, channel_type: &str) -> Option<String> {
        match channel_type {
            "youtube" => Some(format!(
                "https://www.youtube.com/playlist?list={}",
                self.uuid
            )),
            "twitch" => Some(format!(
                "https://www.twitch.tv/collections/{}",
                self.uuid
            )),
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
            uuid: format!("PL{}", laravel::str::random(32)),
            title: fake.sentence(),
            description: fake.paragraph(),
            published_at: laravel::now(),
        })
    }
}
