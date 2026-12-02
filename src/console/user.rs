//! CLI user management (Phase 1): `user:add` and `user:reset-password`.
//!
//! Registration is CLI-only by design — there is no registration page.
//! Both commands are interactive when options are omitted, and scriptable
//! when they are given.

use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::models::{Role, User};

/// Add a user. Prompts for anything not passed as an option.
#[command("user:add")]
pub async fn user_add(
    /// The user's display name.
    #[arg(long)]
    name: Option<String>,
    /// The user's email address.
    #[arg(long)]
    email: Option<String>,
    /// The user's password (at least 8 characters).
    #[arg(long)]
    password: Option<String>,
    /// Make the user an admin.
    #[arg(long)]
    admin: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let name = match name {
        Some(name) if !name.trim().is_empty() => name,
        _ => console.ask("Name").required(true).await?,
    };
    let email = match email {
        Some(email) if !email.trim().is_empty() => email,
        _ => console.ask("Email address").required(true).await?,
    };
    if !is_valid_email(&email) {
        console.error(format!("`{email}` is not a valid email address."));
        return Ok(1);
    }
    if User::query().filter(User::email.eq(&email)).first().await?.is_some() {
        console.error(format!("A user with email `{email}` already exists."));
        return Ok(1);
    }
    let password = match password {
        Some(password) if !password.is_empty() => password,
        _ => console.password("Password").required(true).await?,
    };
    if password.len() < 8 {
        console.error("Password must be at least 8 characters.");
        return Ok(1);
    }
    if !console
        .confirm(format!(
            "Create {} user `{email}`?",
            if admin { "admin" } else { "regular" }
        ))
        .default(true)
        .await?
    {
        console.line("Cancelled.");
        return Ok(1);
    }
    let role = if admin { Role::Admin } else { Role::User };
    let user = create!(User {
        name,
        email,
        password,
        role,
        ..
    })
    .await?;
    console.success(format!("Created user #{} (`{}`).", user.id, user.email));
    Ok(0)
}

/// Reset a user's password. Prompts for the new password when `--password`
/// is not given.
#[command("user:reset-password")]
pub async fn user_reset_password(
    /// The user's email address.
    email: String,
    /// The new password (at least 8 characters).
    #[arg(long)]
    password: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut user) = User::query().filter(User::email.eq(&email)).first().await? else {
        console.error(format!("No user with email `{email}`."));
        return Ok(1);
    };
    let password = match password {
        Some(password) if !password.is_empty() => password,
        _ => console.password("New password").required(true).await?,
    };
    if password.len() < 8 {
        console.error("Password must be at least 8 characters.");
        return Ok(1);
    }
    update!(user { password }).await?;
    console.success(format!("Password reset for `{email}`."));
    Ok(0)
}

fn is_valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}
