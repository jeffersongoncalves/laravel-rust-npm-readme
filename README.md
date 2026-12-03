![Laravel Rust npm Readme](banners/laravel-rust-npm-readme.png)

# Laravel Rust npm Readme

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-npm-readme?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-npm-readme/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-npm-readme/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-npm-readme/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-npm-readme?style=flat-square)](LICENSE.md)

Fetch an npm package's README from the registry and render it to HTML in [Laravel for Rust](https://laravel.com/rust). Results are cached per package, including packages without a README; a registry outage isn't cached. Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-npm-readme](https://github.com/jeffersongoncalves/laravel-npm-readme). The cache lives in process memory.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

> **The HTML is untrusted** (it comes from a third-party README). Raw HTML and `javascript:` links are dropped while rendering, but sanitize it before display anyway.

## Installation

```toml
[dependencies]
laravel-rust-npm-readme = { git = "https://github.com/jeffersongoncalves/laravel-rust-npm-readme" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_npm_readme::NpmReadmeServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `NPM_README_CACHE_MINUTES` | `60` | How long a result (or a missing README) is cached |
| `NPM_README_REGISTRY_URL` | `https://registry.npmjs.org` | |
| `NPM_README_USER_AGENT` | `laravel-npm-readme` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_npm_readme::NpmReadme;

async fn show(npm: Inject<NpmReadme>) -> Option<String> {
    npm.fetch_html("https://www.npmjs.com/package/@acme/ui").await
}
```

`fetch_html` returns `None` in three cases:

- the URL isn't an npmjs.com package page;
- the package has no README;
- the registry is unreachable.

`package_from_url` and `render_markdown` (GFM) are public too.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
