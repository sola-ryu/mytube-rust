//! Command tests: `import:*` and `user:*` through `app.command`.

use std::fs;
use std::path::PathBuf;

use laravel::testing::prelude::*;

use app::models::{Channel, ImportError, ImportRun, Playlist, User, Video, VideoFile};

#[laravel::test]
async fn import_url_command_imports_a_fixture_video(app: Application) -> laravel::Result<()> {
    app.command("import:url test://video/3U8utWFgIpA")
        .await
        .assert_successful()
        .assert_error_output_contains("imported 1 items");

    assert_eq!(Video::query().count().await?, 1);
    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, app::models::ImportRunStatus::Done);
    assert_eq!(run.items_imported, 1);
    Ok(())
}

#[laravel::test]
async fn import_url_command_fails_on_an_unknown_url(app: Application) -> laravel::Result<()> {
    app.command("import:url https://example.com/watch?v=x")
        .await
        .assert_exit_code(1);

    let run = ImportRun::query().first().await?.unwrap();
    assert_eq!(run.status, app::models::ImportRunStatus::Failed);
    Ok(())
}

#[laravel::test]
async fn import_playlist_url_command(app: Application) -> laravel::Result<()> {
    app.command("import:playlist-url test://playlist/PLalanaktion-test")
        .await
        .assert_successful()
        .assert_error_output_contains("imported 3 items");
    assert_eq!(Playlist::query().count().await?, 1);
    assert_eq!(Video::query().count().await?, 2);

    app.command("import:playlist-url test://playlist/PLalanaktion-test --no-items")
        .await
        .assert_successful();
    Ok(())
}

#[laravel::test]
async fn import_channel_url_command(app: Application) -> laravel::Result<()> {
    app.command("import:channel-url test://channel/UCV06EjOa5Ns4P5G7XeGBn1w")
        .await
        .assert_successful()
        .assert_error_output_contains("imported 3 items");
    assert_eq!(Channel::query().count().await?, 1);
    assert_eq!(Video::query().count().await?, 2);

    app.command("import:channel-url test://channel/UCV06EjOa5Ns4P5G7XeGBn1w --playlists")
        .await
        .assert_successful();
    assert_eq!(Playlist::query().count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn import_filesystem_command(app: Application) -> laravel::Result<()> {
    let dir = std::env::temp_dir().join(format!("mytube-test-cmd-fs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].mp4"),
        "fake video bytes",
    )
    .unwrap();
    fs::copy(
        "tests/fixtures/2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json",
        dir.join("2009-11-11 - Alanaktion OS 11 Commercial [3U8utWFgIpA].info.json"),
    )
    .unwrap();

    app.command(&format!("import:filesystem {}", dir.display()))
        .await
        .assert_successful()
        .assert_error_output_contains("imported 1 items");
    assert_eq!(Video::query().count().await?, 1);
    assert_eq!(VideoFile::query().count().await?, 1);
    assert_eq!(ImportRun::query().count().await?, 1);

    // A second run re-imports the same file idempotently (upsert, no duplicate).
    app.command(&format!("import:filesystem {}", dir.display()))
        .await
        .assert_successful()
        .assert_error_output_contains("imported 1 items");
    assert_eq!(Video::query().count().await?, 1);
    assert_eq!(VideoFile::query().count().await?, 1);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn import_filesystem_command_records_errors(app: Application) -> laravel::Result<()> {
    let dir = std::env::temp_dir().join(format!("mytube-test-cmd-fs-err-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("bad [3U8utWFgIpA].mp4"), "fake video bytes").unwrap();
    fs::write(dir.join("bad [3U8utWFgIpA].info.json"), "{ not json").unwrap();

    app.command(&format!("import:filesystem {}", dir.display()))
        .await
        .assert_exit_code(1);
    assert_eq!(ImportError::query().count().await?, 1);

    // Without --retry the failed file is skipped (exit 0, nothing imported).
    app.command(&format!("import:filesystem {}", dir.display()))
        .await
        .assert_successful();

    // With --retry it fails again (the sidecar is still corrupt).
    app.command(&format!("import:filesystem {} --retry", dir.display()))
        .await
        .assert_exit_code(1);

    fs::remove_dir_all(&dir).unwrap();
    Ok(())
}

#[laravel::test]
async fn import_sources_command_lists_sources(app: Application) -> laravel::Result<()> {
    app.command("import:sources")
        .await
        .assert_successful()
        .assert_output_contains("YouTube")
        .assert_output_contains("Twitch")
        .assert_output_contains("Test fixtures");
    Ok(())
}

#[laravel::test]
async fn user_add_command_with_options(app: Application) -> laravel::Result<()> {
    app.command("user:add --name Taylor --email taylor@example.com --password secret123")
        .expects_confirmation("Create regular user `taylor@example.com`?", true)
        .await
        .assert_successful()
        .assert_error_output_contains("Created user");

    let user = User::query()
        .filter(User::email.eq("taylor@example.com"))
        .first()
        .await?
        .unwrap();
    assert_eq!(user.name, "Taylor");
    assert_eq!(user.role, app::models::Role::User);
    assert!(laravel::hash::check("secret123", &user.password).await);

    // A duplicate email fails before any confirmation prompt.
    app.command("user:add --name Other --email taylor@example.com --password secret123")
        .await
        .assert_exit_code(1);
    Ok(())
}

#[laravel::test]
async fn user_add_command_prompts_interactively(app: Application) -> laravel::Result<()> {
    app.command("user:add --admin")
        .expects_question("Name", "Admin User")
        .expects_question("Email address", "admin@example.com")
        .expects_password("Password", "admin-secret")
        .expects_confirmation("Create admin user `admin@example.com`?", true)
        .await
        .assert_successful();

    let user = User::query()
        .filter(User::email.eq("admin@example.com"))
        .first()
        .await?
        .unwrap();
    assert_eq!(user.role, app::models::Role::Admin);
    Ok(())
}

#[laravel::test]
async fn user_add_command_rejects_short_password(app: Application) -> laravel::Result<()> {
    app.command("user:add --name T --email t@example.com --password short")
        .await
        .assert_exit_code(1);
    assert_eq!(User::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn user_reset_password_command(app: Application) -> laravel::Result<()> {
    app.command("user:add --name Taylor --email taylor@example.com --password secret123")
        .expects_confirmation("Create regular user `taylor@example.com`?", true)
        .await
        .assert_successful();

    app.command("user:reset-password taylor@example.com --password new-password-99")
        .await
        .assert_successful()
        .assert_error_output_contains("Password reset");

    let user = User::query()
        .filter(User::email.eq("taylor@example.com"))
        .first()
        .await?
        .unwrap();
    assert!(laravel::hash::check("new-password-99", &user.password).await);
    assert!(!laravel::hash::check("secret123", &user.password).await);

    // Unknown email fails.
    app.command("user:reset-password nobody@example.com --password new-password-99")
        .await
        .assert_exit_code(1);
    Ok(())
}

#[allow(dead_code)]
fn _unused(_path: PathBuf) {}
