use laravel::config::Section;
use laravel::http::{Json, Response};
use laravel::prelude::*;
use laravel::view::View;

use crate::config::mytube::MyTube;

pub async fn manifest() -> laravel::Result<Response> {
    let name = laravel::config::config().app.name.clone();
    Ok(Json(serde_json::json!({
        "$schema": "https://json.schemastore.org/web-manifest-combined.json",
        "name": name,
        "start_url": "/",
        "display": "minimal-ui",
        "icons": [
            { "src": "/icon.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "any maskable" },
            { "src": "/icon.png", "sizes": "512x512", "type": "image/png", "purpose": "any maskable" },
            { "src": "/favicon.svg", "sizes": "any", "type": "image/svg+xml", "purpose": "monochrome" },
        ],
    }))
    .with_header("content-type", "application/manifest+json")
    .into_response())
}

pub async fn robots(config: Section<MyTube>) -> laravel::Result<Response> {
    let mut text = "User-agent: *\nDisallow:".to_string();
    if !config.robots {
        text.push_str(" /");
    }
    text.push('\n');
    Ok(([(laravel::http::header::CONTENT_TYPE, "text/plain")], text).into_response())
}

pub async fn opensearch() -> laravel::Result<Response> {
    let name = laravel::config::config().app.name.clone();
    let view: View = view("meta.opensearch", data! { name });
    Ok(view.with_header("content-type", "application/xml").into_response())
}
