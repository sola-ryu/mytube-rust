use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::search::Searchable;
use laravel::time::Timestamp;

use crate::models::{Playlist, Video};

#[model(searchable, route_key = "uuid")]
pub struct Channel {
    pub id: i64,
    pub uuid: String,
    #[search]
    pub title: String,
    #[search]
    pub description: String,
    pub custom_url: Option<String>,
    pub country: Option<String>,
    #[default]
    #[search(filterable)]
    pub r#type: String,
    #[search(filterable, sortable)]
    pub published_at: Option<Timestamp>,
    pub image_url: Option<String>,
    pub image_url_lg: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub videos: HasMany<Video>,
    #[has_many]
    pub playlists: HasMany<Playlist>,
}

impl Searchable for Channel {}

impl Channel {
    /// Whether this channel's source supports playlists (PHP:
    /// `ChannelPlaylistController` 404s otherwise). YouTube and Twitch do;
    /// Twitter and Floatplane don't.
    pub fn supports_playlists(&self) -> bool {
        matches!(self.r#type.as_str(), "youtube" | "twitch")
    }
}

#[factory(Channel)]
pub struct ChannelFactory;

impl ChannelFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Channel> {
        let uuid = laravel::str::random(11);
        create!(Channel {
            uuid: uuid.clone(),
            title: fake.name(),
            description: fake.paragraph(),
            custom_url: fake.user_name(),
            country: fake.country_code(),
            image_url: format!("https://picsum.photos/seed/{uuid}/160"),
            image_url_lg: format!("https://picsum.photos/seed/{uuid}/512"),
            published_at: laravel::now(),
        })
    }
}
