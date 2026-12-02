use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Channel, Playlist, Video};

/// CLI-managed only (decision #3): `user:add` / password reset from the
/// console, no registration page, no mail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Admin,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[default]
    pub role: Role,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(
        table = "user_favorite_videos",
        foreign_join_key = "user_id",
        related_join_key = "video_id"
    )]
    pub favorite_videos: BelongsToMany<Video>,
    #[belongs_to_many(
        table = "user_favorite_playlists",
        foreign_join_key = "user_id",
        related_join_key = "playlist_id"
    )]
    pub favorite_playlists: BelongsToMany<Playlist>,
    #[belongs_to_many(
        table = "user_favorite_channels",
        foreign_join_key = "user_id",
        related_join_key = "channel_id"
    )]
    pub favorite_channels: BelongsToMany<Channel>,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(Role::Admin))
    }
}
