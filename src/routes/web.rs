use laravel::prelude::*;

use crate::http::handlers::{auth, channels, home, meta, playlists, videos};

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

    route.get("/manifest.json", meta::manifest);
    route.get("/robots.txt", meta::robots);
    route.get("/opensearch.xml", meta::opensearch);

    route.get("/login", auth::show_login);
    route.post("/login", auth::login);
    route.post("/logout", auth::logout);

    route.fallback(async || laravel::abort(404));
}
