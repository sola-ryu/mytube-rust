use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::{auth, channels, favorites, home, meta, playlists, stream, videos};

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

    route.fallback(async || laravel::abort(404));
}
