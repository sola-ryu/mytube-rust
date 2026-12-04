//! Trusted proxies: the app believes `X-Forwarded-*` headers only
//! from the proxies in `TRUSTED_PROXIES`, so generated links come out
//! `https://` behind a terminating reverse proxy — and stay `http://`
//! when the headers come from anyone else.
use laravel::testing::prelude::*;

fn app_trusting(proxies: &str) -> Application {
    app::testing::configure()
        .with_envs([("TRUSTED_PROXIES", proxies)])
        .create()
}

#[laravel::test]
async fn forwarded_https_from_a_trusted_proxy_makes_https_links() -> laravel::Result<()> {
    let app = app_trusting("172.17.0.0/16");

    app.get("/opensearch.xml")
        .with_ip([172, 17, 0, 2])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "mytube.example.com")
        .header("x-forwarded-for", "203.0.113.7")
        .await
        .assert_ok()
        .assert_see("https://mytube.example.com/search")
        .assert_see("https://mytube.example.com/favicon.ico")
        .assert_dont_see("http://mytube.example.com");

    Ok(())
}

#[laravel::test]
async fn forwarded_https_from_an_untrusted_peer_is_ignored() -> laravel::Result<()> {
    let app = app_trusting("172.17.0.0/16");

    app.get("/opensearch.xml")
        .with_ip([198, 51, 100, 9])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "mytube.example.com")
        .header("x-forwarded-for", "203.0.113.7")
        .await
        .assert_ok()
        .assert_dont_see("https://mytube.example.com");

    Ok(())
}

#[laravel::test]
async fn the_default_docker_ranges_trust_a_traefik_container() -> laravel::Result<()> {
    // No TRUSTED_PROXIES set: the default (172.16.0.0/12, 10.0.0.0/8)
    // covers a Traefik container on Docker's default bridge (172.17.x).
    let app = app::testing::configure().create();

    app.get("/opensearch.xml")
        .with_ip([172, 17, 0, 2])
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "mytube.example.com")
        .await
        .assert_ok()
        .assert_see("https://mytube.example.com/search");

    Ok(())
}

#[test]
#[should_panic(expected = "isn't an IP address or network")]
fn an_invalid_trusted_proxy_entry_refuses_to_boot() {
    app::testing::configure()
        .with_envs([("TRUSTED_PROXIES", "proxy.internal")])
        .create();
}
