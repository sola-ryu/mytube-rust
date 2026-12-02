//! Import commands (Phase 1): `import:url`, `import:playlist-url`,
//! `import:channel-url`, `import:filesystem`, `import:sources`.
//!
//! Every command creates an [`ImportRun`], runs the engine, finishes the
//! run, and prints a one-line summary. A run with any failed item exits 1.

use std::path::PathBuf;

use laravel::config::Section;
use laravel::console::{Console, command};

use crate::config::mytube::MyTube;
use crate::import::engine::{self, FilesystemOptions, ImportOutcome};
use crate::import::ytdlp::YtDlpSource;
use crate::models::{ImportRunKind, SourceType};

/// Import one or more URLs, dispatching on what each URL is.
#[command("import:url")]
pub async fn import_url(
    /// The URL(s) to import.
    #[arg(required = true)]
    urls: Vec<String>,
    /// Force one source (`youtube`), instead of detecting it from the URL.
    #[arg(long)]
    source: Option<String>,
    /// Import a playlist's metadata only, without its items.
    #[arg(long)]
    no_items: bool,
    console: &mut Console,
    config: Section<MyTube>,
) -> laravel::Result<u8> {
    let registry = crate::import::registry(&config);
    let forced = match source {
        Some(name) => Some(parse_source(&name)?),
        None => None,
    };
    let mut failed = false;
    for url in urls {
        let source_type = forced.or_else(|| registry.detect(&url).map(|(source, _)| source.source_type()));
        let mut run = engine::start_run(ImportRunKind::Url, source_type, &url).await?;
        let result = match forced {
            Some(forced_type) => engine::import_url_from_source(&registry, forced_type, &url, !no_items).await,
            None => engine::import_url(&registry, &url, !no_items).await,
        };
        match result {
            Ok(outcome) => {
                finish(&mut run, &outcome, console, &url).await?;
                if outcome.errors > 0 {
                    failed = true;
                }
            }
            Err(e) => {
                let outcome = ImportOutcome {
                    items_imported: 0,
                    errors: 1,
                };
                engine::finish_run(&mut run, &outcome).await?;
                console.error(format!("{url}: {e}"));
                failed = true;
            }
        }
    }
    Ok(u8::from(failed))
}

/// Import a playlist URL, with its items unless `--no-items` is given.
#[command("import:playlist-url")]
pub async fn import_playlist_url(
    /// The playlist URL to import.
    url: String,
    /// Import the playlist's metadata only, without its items.
    #[arg(long)]
    no_items: bool,
    console: &mut Console,
    config: Section<MyTube>,
) -> laravel::Result<u8> {
    let registry = crate::import::registry(&config);
    let source_type = registry.detect(&url).map(|(source, _)| source.source_type());
    let mut run = engine::start_run(ImportRunKind::Playlist, source_type, &url).await?;
    match engine::import_playlist_url(&registry, &url, !no_items).await {
        Ok(outcome) => {
            finish(&mut run, &outcome, console, &url).await?;
            Ok(u8::from(outcome.errors > 0))
        }
        Err(e) => {
            engine::finish_run(
                &mut run,
                &ImportOutcome {
                    items_imported: 0,
                    errors: 1,
                },
            )
            .await?;
            console.error(format!("{url}: {e}"));
            Ok(1)
        }
    }
}

/// Import a channel URL: the channel, then its videos and/or playlists.
#[command("import:channel-url")]
pub async fn import_channel_url(
    /// The channel URL to import.
    url: String,
    /// Also import the channel's playlists (videos are imported by default).
    #[arg(long)]
    playlists: bool,
    /// Import only the channel's videos.
    #[arg(long)]
    videos: bool,
    console: &mut Console,
    config: Section<MyTube>,
) -> laravel::Result<u8> {
    let registry = crate::import::registry(&config);
    let source_type = registry.detect(&url).map(|(source, _)| source.source_type());
    let mut run = engine::start_run(ImportRunKind::Channel, source_type, &url).await?;
    // Neither flag means videos; --playlists adds playlists on top.
    let include_videos = videos || !playlists;
    let result = engine::import_channel_url(&registry, &url, include_videos, playlists).await;
    match result {
        Ok(outcome) => {
            finish(&mut run, &outcome, console, &url).await?;
            Ok(u8::from(outcome.errors > 0))
        }
        Err(e) => {
            engine::finish_run(
                &mut run,
                &ImportOutcome {
                    items_imported: 0,
                    errors: 1,
                },
            )
            .await?;
            console.error(format!("{url}: {e}"));
            Ok(1)
        }
    }
}

/// Import a directory of yt-dlp output (videos + sidecar `.info.json`).
#[command("import:filesystem")]
pub async fn import_filesystem(
    /// The directory to scan, recursively.
    directory: PathBuf,
    /// Only import files for this source (`youtube`).
    #[arg(long)]
    source: Option<String>,
    /// Exclude paths matching these globs (a bare pattern matches anywhere).
    #[arg(long)]
    exclude: Vec<String>,
    /// Re-import files that previously failed instead of skipping them.
    #[arg(short, long)]
    retry: bool,
    console: &mut Console,
    config: Section<MyTube>,
) -> laravel::Result<u8> {
    let source_type = match source {
        Some(name) => Some(parse_source(&name)?),
        None => None,
    };
    let subject = directory.to_string_lossy().into_owned();
    let mut run = engine::start_run(ImportRunKind::Filesystem, source_type, &subject).await?;
    let options = FilesystemOptions {
        source: source_type,
        exclude,
        retry,
    };
    match engine::import_filesystem(&directory, &options, &config).await {
        Ok(outcome) => {
            finish(&mut run, &outcome, console, &subject).await?;
            Ok(u8::from(outcome.errors > 0))
        }
        Err(e) => {
            engine::finish_run(
                &mut run,
                &ImportOutcome {
                    items_imported: 0,
                    errors: 1,
                },
            )
            .await?;
            console.error(format!("{subject}: {e}"));
            Ok(1)
        }
    }
}

/// List the registered import sources and whether yt-dlp is available.
#[command("import:sources")]
pub async fn import_sources(console: &mut Console, config: Section<MyTube>) {
    let registry = crate::import::registry(&config);
    for (source_type, display_name) in registry.list() {
        console.line(format!("{} ({})", source_type.display_name(), display_name));
    }
    let ytdlp = YtDlpSource::new(config.ytdl_path.clone());
    match ytdlp.version().await {
        Some(version) => console.line(format!("yt-dlp {version} ({})", config.ytdl_path)),
        None => console.line(format!("yt-dlp not found ({})", config.ytdl_path)),
    }
}

/// Finish a run and print its summary. Returns nothing; the caller decides
/// the exit code from the outcome.
async fn finish(
    run: &mut crate::models::ImportRun,
    outcome: &ImportOutcome,
    console: &mut Console,
    subject: &str,
) -> laravel::Result<()> {
    engine::finish_run(run, outcome).await?;
    if outcome.errors > 0 {
        console.error(format!(
            "{subject}: imported {} items, {} failed (run #{})",
            outcome.items_imported, outcome.errors, run.id
        ));
    } else {
        console.success(format!(
            "{subject}: imported {} items (run #{})",
            outcome.items_imported, run.id
        ));
    }
    Ok(())
}

fn parse_source(name: &str) -> laravel::Result<SourceType> {
    SourceType::from_name(&name.to_ascii_lowercase()).ok_or_else(|| {
        laravel::Error::msg(format!(
            "unknown source `{name}` (known: youtube, twitch, twitter, floatplane)"
        ))
    })
}
