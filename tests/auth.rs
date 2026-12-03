//! Session login against a real PHP bcrypt hash.
//!
//! The hash below is the PHP `UserFactory` hash for the password
//! `password` (`$2y$10$92IXUNpkjO0rOQ5byMi.Ye4oKoEa3Ro9llC/.og/at2.uheWG/igi`),
//! stored verbatim via `PasswordHash::from`, as the Rust side must accept
//! hashes PHP wrote. Re-based onto the Inertia login page.
use app::models::{Role, User};
use laravel::hash::PasswordHash;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

const PHP_PASSWORD_HASH: &str = "$2y$10$92IXUNpkjO0rOQ5byMi.Ye4oKoEa3Ro9llC/.og/at2.uheWG/igi";

async fn user_with_php_hash() -> laravel::Result<User> {
    let mut user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
        role: Role::Admin,
    })
    .await?;
    update!(user {
        password: PasswordHash::from(PHP_PASSWORD_HASH),
    })
    .await?;
    Ok(user)
}

#[laravel::test]
async fn the_login_page_renders(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login");

    Ok(())
}

#[laravel::test]
async fn login_succeeds_with_a_php_bcrypt_hash(app: Application) -> laravel::Result<()> {
    let user = user_with_php_hash().await?;

    app.post("/login")
        .form([
            ("email", "test@example.com"),
            ("password", "password"),
            ("remember", "true"),
        ])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn login_fails_with_the_wrong_password(app: Application) -> laravel::Result<()> {
    user_with_php_hash().await?;

    app.post("/login")
        .from("/login")
        .form([
            ("email", "test@example.com"),
            ("password", "not-the-password"),
            ("remember", "true"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_fails_for_an_unknown_email(app: Application) -> laravel::Result<()> {
    app.post("/login")
        .from("/login")
        .form([
            ("email", "nobody@example.com"),
            ("password", "password"),
            ("remember", "true"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn logout_ends_the_session(app: Application) -> laravel::Result<()> {
    let user = user_with_php_hash().await?;

    let response = app
        .post("/login")
        .form([
            ("email", "test@example.com"),
            ("password", "password"),
            ("remember", "true"),
        ])
        .await;
    response.assert_authenticated_as(&user);

    app.post("/logout")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}
