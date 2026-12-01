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
    /// Display name of the channel's source (PHP `Source::getDisplayName`).
    pub fn display_name(&self) -> &'static str {
        display_name_for(&self.r#type)
    }

    /// Public URL of the channel on its source platform (PHP
    /// `Source::channelLink`).
    pub fn source_link(&self) -> Option<String> {
        let username = self
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("username"))
            .and_then(|username| username.as_str());
        channel_source_link_for(&self.r#type, &self.uuid, self.custom_url.as_deref(), username)
    }

    /// Whether this channel's source supports playlists (PHP:
    /// `ChannelPlaylistController` 404s otherwise). YouTube and Twitch do;
    /// Twitter and Floatplane don't.
    pub fn supports_playlists(&self) -> bool {
        matches!(self.r#type.as_str(), "youtube" | "twitch")
    }
}

/// Display name for a source type, shared by [`Channel::display_name`] and
/// the template helper (templates only see serialized values, not methods).
pub fn display_name_for(type_: &str) -> &'static str {
    match type_ {
        "youtube" => "YouTube",
        "twitch" => "Twitch",
        "twitter" => "Twitter",
        "floatplane" => "Floatplane",
        _ => "Video",
    }
}

/// Public URL of a channel on its source platform, from plain fields, so
/// templates can compute it from a serialized channel value.
pub fn channel_source_link_for(
    type_: &str,
    uuid: &str,
    custom_url: Option<&str>,
    username: Option<&str>,
) -> Option<String> {
    match type_ {
        "youtube" => Some(match username {
            Some(username) => format!("https://www.youtube.com/@{username}"),
            None => format!("https://www.youtube.com/channel/{uuid}"),
        }),
        "twitch" => custom_url.map(|custom_url| format!("https://www.twitch.tv/{custom_url}")),
        "twitter" => custom_url.map(|custom_url| format!("https://twitter.com/{custom_url}")),
        "floatplane" => custom_url.map(|custom_url| format!("https://www.floatplane.com/channel/{custom_url}")),
        _ => None,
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
