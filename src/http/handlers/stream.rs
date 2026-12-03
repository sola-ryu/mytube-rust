use laravel::http::{File, Request, Response};
use laravel::prelude::*;

use crate::http::handlers::support::best_file;
use crate::models::{User, Video};

/// `GET /stream/{video}` — the playback proxy from Spike H: streams the
/// video's best local file with HTTP Range support (`File::new` handles
/// conditional and range requests, 404 for a missing file).
///
/// Auth is checked here, not by the `Authenticate` middleware, so guests
/// always get a plain 401 instead of a login redirect — a redirect is
/// useless to a `<video>` element, and a 401 lets the page fall back to
/// the embed.
pub async fn stream(video: Video, request: Request) -> laravel::Result<Response> {
    let user: Option<User> = request.user().await?;
    if user.is_none() {
        return Err(laravel::abort(401));
    }

    let mut video = video;
    video.load(Video::files).await?;
    let Some(file) = best_file(&video.files) else {
        return Err(laravel::abort(404));
    };
    Ok(File::new(file.path.clone()).into_response())
}
