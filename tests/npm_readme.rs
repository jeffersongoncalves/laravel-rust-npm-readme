use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_npm_readme::{NpmReadme, package_from_url, render_markdown};
use serde_json::json;

#[test]
fn package_urls() {
    assert_eq!(
        package_from_url("https://www.npmjs.com/package/@acme/ui?activeTab=readme").as_deref(),
        Some("@acme/ui")
    );
    assert_eq!(
        package_from_url("npmjs.com/package/left-pad").as_deref(),
        Some("left-pad")
    );
    assert_eq!(
        package_from_url("https://evil.com/npmjs.com/package/x"),
        None
    );
    assert_eq!(package_from_url("https://www.npmjs.com/search?q=x"), None);
}

#[test]
fn markdown_drops_raw_html() {
    let html = render_markdown("# A\n\n<script>x</script>");
    assert!(html.contains("<h1>A</h1>") && !html.contains("<script>"));
}

#[tokio::test]
async fn fetches_and_caches_including_missing() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let http = client::fake()
                .with(
                    "https://registry.npmjs.org/@acme%2Fui",
                    json!({ "readme": "# UI" }),
                )
                .with(
                    "https://registry.npmjs.org/empty",
                    json!({ "readme": "ERROR: No README data found!" }),
                )
                .with(
                    "https://registry.npmjs.org/down",
                    client::response().status(503),
                );
            let npm = NpmReadme::default();

            let html = npm
                .fetch_html("https://www.npmjs.com/package/@acme/ui")
                .await
                .unwrap();
            assert!(html.contains("<h1>UI</h1>"));
            npm.fetch_html("https://www.npmjs.com/package/@acme/ui")
                .await
                .unwrap();
            assert!(
                npm.fetch_html("https://www.npmjs.com/package/empty")
                    .await
                    .is_none()
            );
            assert!(
                npm.fetch_html("https://www.npmjs.com/package/empty")
                    .await
                    .is_none()
            );
            assert!(
                npm.fetch_html("https://www.npmjs.com/package/down")
                    .await
                    .is_none()
            );
            assert!(
                npm.fetch_html("https://www.npmjs.com/package/down")
                    .await
                    .is_none()
            );

            // ui + empty cached once each; the 503 is retried.
            assert_eq!(http.sent().len(), 4);
            assert_eq!(
                http.sent()[0].header("user-agent"),
                Some("laravel-npm-readme")
            );
        })
        .await;
}
