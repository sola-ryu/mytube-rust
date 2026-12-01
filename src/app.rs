use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::http::handlers::support::{
    channel_source_link, format_time, limit_text, playlist_source_link, sources_json, video_source_link,
};
use crate::http::middleware::{HandleInertiaRequests, example_middleware, share_user};
use crate::models::User;
use crate::models::display_name_for;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_views(|views, config| {
            // Every view gets the source-type map for the filter components.
            views.share("sources", sources_json());
            views.share("app_name", config.app.name.clone());
            views.minijinja(|environment| {
                environment.add_filter("format_time", |seconds: i64| format_time(seconds));
                environment.add_filter("limit", limit_text);
                environment.add_function("source_name", |type_: String| display_name_for(&type_));
                environment.add_function("channel_source_link", channel_source_link);
                environment.add_function("video_source_link", video_source_link);
                environment.add_function("playlist_source_link", playlist_source_link);
            });
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware)
                    .append(share_user);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
