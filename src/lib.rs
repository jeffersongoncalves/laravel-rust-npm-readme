//! Fetch an npm package README from the registry and render it to HTML for Laravel for Rust,
//! cached per package (missing READMEs too; registry outages are not cached).
//!
//! The returned HTML is UNTRUSTED (third-party README). Sanitize it before display.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::PendingRequest;
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag};
use regex::Regex;
use serde_json::Value;

const NO_README: &str = "ERROR: No README data found!";

/// Package config, read from `NPM_README_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpmReadmeConfig {
    /// `NPM_README_CACHE_MINUTES`, default 60.
    pub cache_for: Duration,
    /// `NPM_README_REGISTRY_URL`, default `https://registry.npmjs.org`.
    pub registry_url: String,
    /// `NPM_README_USER_AGENT`, default `laravel-npm-readme`.
    pub user_agent: String,
}

impl Default for NpmReadmeConfig {
    fn default() -> Self {
        Self {
            cache_for: Duration::from_secs(60 * 60),
            registry_url: "https://registry.npmjs.org".into(),
            user_agent: "laravel-npm-readme".into(),
        }
    }
}

/// Rendered HTML (or `None` for no README) and when it was fetched.
type Cached = (Option<String>, Instant);

/// README fetcher with a per-process cache keyed by package.
#[derive(Debug, Clone, Default)]
pub struct NpmReadme {
    config: NpmReadmeConfig,
    // ponytail: per-process memory cache, lost on restart; move to laravel cache if that matters.
    cache: Arc<Mutex<HashMap<String, Cached>>>,
}

impl NpmReadme {
    #[must_use]
    pub fn new(config: NpmReadmeConfig) -> Self {
        Self {
            config,
            cache: Arc::default(),
        }
    }

    /// README HTML for an npmjs.com package URL, or `None` when the URL isn't a package page,
    /// the package has no README, or the registry is unreachable.
    pub async fn fetch_html(&self, npm_url: &str) -> Option<String> {
        let package = package_from_url(npm_url)?;
        if let Some((html, at)) = self.cache.lock().ok()?.get(&package).cloned()
            && at.elapsed() < self.config.cache_for
        {
            return html;
        }
        // Outer None = registry failure (not cached); inner None = no README (cached).
        let html = self.render_package_readme(&package).await?;
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(package, (html.clone(), Instant::now()));
        }
        html
    }

    async fn render_package_readme(&self, package: &str) -> Option<Option<String>> {
        let response = PendingRequest::new()
            .header("User-Agent", &self.config.user_agent)
            .accept_json()
            .get(format!(
                "{}/{}",
                self.config.registry_url.trim_end_matches('/'),
                package.replace('/', "%2F")
            ))
            .send()
            .await
            .ok()?;
        let status = response.status();
        if !status.is_success() {
            return status.is_client_error().then_some(None);
        }
        let body: Value = response.json().unwrap_or(Value::Null);
        let readme = body["readme"].as_str().map(str::trim).unwrap_or_default();
        Some((!readme.is_empty() && readme != NO_README).then(|| render_markdown(readme)))
    }
}

/// `name` or `@scope/name` from an npmjs.com package URL.
#[must_use]
pub fn package_from_url(url: &str) -> Option<String> {
    static HOST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:https?://)?(?:www\.)?npmjs\.com(?:[/?#]|$)").expect("valid pattern")
    });
    static PACKAGE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"/package/(@[^/?#]+/[^/?#]+|[^/?#]+)").expect("valid pattern")
    });
    let url = url.trim();
    if !HOST.is_match(url) {
        return None;
    }
    PACKAGE
        .captures(url)
        .map(|m| m[1].trim_end_matches('/').to_owned())
}

/// GitHub-flavoured markdown → HTML. Raw HTML is dropped and unsafe link schemes are blanked.
#[must_use]
pub fn render_markdown(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM;
    let safe = |url: CowStr<'static>| -> CowStr<'static> {
        let lower = url.trim().to_ascii_lowercase();
        if ["javascript:", "vbscript:", "file:", "data:"]
            .iter()
            .any(|scheme| lower.starts_with(scheme))
        {
            CowStr::Borrowed("")
        } else {
            url
        }
    };
    let events = Parser::new_ext(markdown, options).filter_map(|event| match event {
        Event::Html(_) | Event::InlineHtml(_) => None,
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Some(Event::Start(Tag::Link {
            link_type,
            dest_url: safe(dest_url.into_static()),
            title,
            id,
        })),
        other => Some(other),
    });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, events);
    html
}

/// Reads `NPM_README_*` env vars and registers a shared [`NpmReadme`].
pub struct NpmReadmeServiceProvider;

impl ServiceProvider for NpmReadmeServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = NpmReadmeConfig::default();
        config.set(NpmReadmeConfig {
            cache_for: env
                .get::<u64>("NPM_README_CACHE_MINUTES")
                .map_or(defaults.cache_for, |m| Duration::from_secs(m * 60)),
            registry_url: env
                .get("NPM_README_REGISTRY_URL")
                .unwrap_or(defaults.registry_url),
            user_agent: env
                .get("NPM_README_USER_AGENT")
                .unwrap_or(defaults.user_agent),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<NpmReadmeConfig>().clone();
        app.instance(NpmReadme::new(config));
    }
}
