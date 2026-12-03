//! Port of the PHP `MetaTest`: manifest, robots.txt, opensearch.
//! These are plain responses, not Inertia pages, so they re-base verbatim.
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_manifest_describes_the_app(app: Application) -> laravel::Result<()> {
    app.get("/manifest.json")
        .await
        .assert_ok()
        .assert_header("content-type", "application/manifest+json")
        .assert_json(json!({
            "name": "MyTube",
            "display": "minimal-ui",
        }));

    Ok(())
}

#[laravel::test]
async fn robots_allows_crawling_by_default(app: Application) -> laravel::Result<()> {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_header("content-type", "text/plain")
        .assert_see("Disallow:")
        .assert_dont_see("Disallow: /");

    Ok(())
}

#[laravel::test]
async fn robots_disallows_everything_when_disabled(_app: Application) -> laravel::Result<()> {
    let app = app::testing::configure()
        .with_envs([("ALLOW_ROBOTS", "false")])
        .create();

    app.get("/robots.txt").await.assert_ok().assert_see("Disallow: /");

    Ok(())
}

#[laravel::test]
async fn the_opensearch_description_renders(app: Application) -> laravel::Result<()> {
    app.get("/opensearch.xml")
        .await
        .assert_ok()
        .assert_header("content-type", "application/xml")
        .assert_see("<OpenSearchDescription");

    Ok(())
}
