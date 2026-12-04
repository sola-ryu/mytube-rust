use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::mytube::MyTube;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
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
        .with_middleware(|middleware, config| {
            // Trust the reverse proxy's X-Forwarded-* headers (scheme,
            // host, client IP) — otherwise every link the app generates
            // behind Traefik comes out http://. The list comes from
            // TRUSTED_PROXIES and defaults to the Docker bridge ranges.
            // The error renders with its Display message, so a bad
            // entry names itself: "`x` isn't an IP address or network".
            middleware
                .try_trust_proxies(&config.section::<MyTube>().trusted_proxies)
                .unwrap_or_else(|error| {
                    panic!(
                        "TRUSTED_PROXIES must be a comma-separated list of IP addresses, CIDR networks, or `*`: {error}"
                    )
                });

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
