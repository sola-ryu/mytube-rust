use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::{admin, auth, channels, favorites, home, meta, playlists, stream, videos};
use crate::http::middleware::require_admin;

pub fn routes(route: &mut Router) {
    route.get("/", home::index);
    route.get("/search", home::search);

    route.get("/videos", videos::index);
    route.get("/videos/{video}", videos::show);

    route.get("/channels", channels::index);
    route.get("/channels/{channel}", channels::show);
    route.get("/channels/{channel}/videos", channels::videos);
    route.get("/channels/{channel}/playlists", channels::playlists);
    route.get("/channels/{channel}/search", channels::search);

    route.get("/playlists", playlists::index);
    route.get("/playlists/{playlist}", playlists::show);

    // Admin-only destroys (PHP's resource `destroy` routes): guests are
    // redirected to login by `Authenticate`, signed-in non-admins get a
    // 403 from `require_admin` — the same pair that guards `/admin`.
    route.middleware(Authenticate).middleware(require_admin).group(|route| {
        route.delete("/videos/{video}", videos::destroy);
        route.delete("/channels/{channel}", channels::destroy);
        route.delete("/playlists/{playlist}", playlists::destroy);
    });

    route.get("/stream/{video}", stream::stream);

    route.get("/manifest.json", meta::manifest);
    route.get("/robots.txt", meta::robots);
    route.get("/opensearch.xml", meta::opensearch);

    route.get("/login", auth::show_login);
    route.post("/login", auth::login);
    route.post("/logout", auth::logout);

    route.middleware(Authenticate).group(|route| {
        route.get("/favorites", favorites::index);
        route.post("/favorites/toggleVideo", favorites::toggle_video);
        route.post("/favorites/togglePlaylist", favorites::toggle_playlist);
        route.post("/favorites/toggleChannel", favorites::toggle_channel);
    });

    route
        .prefix("/admin")
        .middleware(Authenticate)
        .middleware(require_admin)
        .group(|route| {
            route.get("/", admin::index);
            route.post("/videos", admin::import_videos);
            route.post("/playlists", admin::import_playlists);
            route.post("/channels", admin::import_channels);
            route.get("/missing", admin::missing);
            route.post("/missing/{video}/download", admin::download_missing_video);
            route.post("/missing/download-all", admin::download_all_missing);
            route.get("/queue", admin::queue);
            route.post("/queue/runs/{import_run}/retry", admin::retry_run);
            route.post("/queue/errors/{import_error}/retry", admin::retry_error);
            route.post("/queue/prune", admin::prune_stale_runs);
        });

    route.fallback(async || laravel::abort(404));
}
