use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::User;

/// The login form. PHP posts a hidden `remember=true` and the form has no
/// remember-me checkbox, so `remember` defaults to true when absent.
#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default = "default_true")]
    remember: bool,
}

fn default_true() -> bool {
    true
}

#[laravel::auth::page(login)]
pub async fn show_login() -> laravel::Result<Page> {
    Ok(inertia::render("Auth/Login", props! {}))
}

pub async fn login(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password)
        .remember(form.remember)
        .await?;

    // PHP's HOME is `/`; on success, return to the originally requested
    // URL when one was saved, else home.
    Ok(Redirect::intended(crate::http::handlers::home::index, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(redirect!(crate::http::handlers::home::index))
}
