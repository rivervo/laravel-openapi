# Changelog

All notable changes to this package are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## 0.6.0 — 2026-12-30

- Requires laravel-rust 0.7 (`laravel-rust = "0.7"`). No code changes: the crate uses none of the APIs 0.6 and 0.7 changed. 0.7 still doesn't give request handlers the route table, so `remember_routes(&app)` is still needed. Applications on laravel-rust 0.5 keep using 0.5.x. Applications follow the [laravel-rust upgrade guide](https://github.com/laravel/rust-framework/blob/v0.7.0/docs/upgrade.md) (sections 0.6.0 and 0.7.0).

## 0.5.0 — 2026-12-24

- Requires laravel-rust 0.5 (`laravel-rust = "0.5"`). The crate uses none of the APIs 0.5 changed, so its code doesn't change. Thanks @tpharaoh, #3. Applications on laravel-rust 0.4 keep using 0.4.x. 0.5 still doesn't give request handlers the route table, so `remember_routes(&app)` is still needed. Applications follow the [laravel-rust upgrade guide](https://github.com/laravel/rust-framework/blob/v0.5.0/docs/upgrade.md).
- Dependency updates in the lockfile, including tokio 1.55.0 and libc 0.2.192.

## 0.4.0 — 2026-12-17

- Requires laravel-rust 0.4 (no code changes). Applications on laravel-rust 0.3 stay on the previous release. Thanks @MElkmeshi, #2.
- Cargo.lock updated to the latest compatible dependencies, including indexmap 2.15.0 (#1) and tokio 1.54.2.

## 0.3.0 — 2026-12-09

- Requires laravel-rust 0.3 (`laravel-rust = "0.3"`; unified database API without sqlx, CSRF mismatches answered with 403); see the [laravel-rust upgrade guide](https://github.com/laravel/rust-framework/blob/v0.3.0/docs/upgrade.md) for the application side.
- The document leaves out the fallback laravel-rust 0.3 registers under the API prefix (`/api/{fallback}`, a JSON `404` for unknown API URIs), as Laravel has no such route and Scramble never lists it. A fallback the application declares in its API routes replaces it and is documented as before.

## 0.2.0 — 2026-12-04

- Requires laravel-rust 0.2. Its `laravel::db::migrations!` macro is now declared at module level (`laravel::db::migrations!(fn migrations = "...");`), so applications on laravel-rust 0.1 stay on the previous release.

## 0.1.2 — 2026-12-02

- The `/docs/api` page's `<script>` and `<style>` tags and the Stoplight Elements stylesheet `<link>` carry the request's Content Security Policy nonce (`laravel::view::csp_nonce()`, which laravel-csp sets) as `nonce="..."`, so a nonce-based policy no longer blocks them. Without a nonce, they have no `nonce` attribute.
- The `<body>`'s inline `style="height: 100vh; overflow-y: hidden"`, which a Content Security Policy blocks, moved into the page's stylesheet (with `!important`, so it still wins as the inline style did). The page looks the same.

## 0.1.1 — 2026-12-02

- The README said the document is OpenAPI 3.1.0; it is 3.1.2 (`OPENAPI_VERSION`), as Scramble's.

## 0.1.0 — 2026-12-02

First release.
