use laravel::config::Section;
use laravel::http::{Json, Request, Response};
use laravel::prelude::*;

use crate::config::mytube::MyTube;

pub async fn manifest() -> laravel::Result<Response> {
    let name = laravel::config().app.name.clone();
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

pub async fn opensearch(request: Request) -> laravel::Result<Response> {
    let name = laravel::config().app.name.clone();
    let host = request.host();
    let xml = format!(
        "<OpenSearchDescription xmlns=\"http://a9.com/-/spec/opensearch/1.1/\" xmlns:moz=\"http://www.mozilla.org/2006/browser/search/\">\n    <ShortName>{name}</ShortName>\n    <Description>Search {name}</Description>\n    <InputEncoding>UTF-8</InputEncoding>\n    <Image width=\"16\" height=\"16\" type=\"image/x-icon\">http://{host}/favicon.ico</Image>\n    <Url type=\"text/html\" template=\"http://{host}/search\">\n        <Param name=\"q\" value=\"{{searchTerms}}\"/>\n    </Url>\n    <Url type=\"application/opensearchdescription+xml\"\n        rel=\"self\"\n        template=\"http://{host}/opensearch.xml\"/>\n    <moz:SearchForm>http://{host}/</moz:SearchForm>\n</OpenSearchDescription>\n"
    );
    Ok(([(laravel::http::header::CONTENT_TYPE, "application/xml")], xml).into_response())
}
