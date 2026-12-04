# Changelog

All notable changes to this package are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

## 0.2.0 — 2026-12-04

- Requires laravel-rust 0.2. Its `laravel::db::migrations!` macro is now declared at module level (`laravel::db::migrations!(fn migrations = "...");`), so applications on laravel-rust 0.1 stay on the previous release.

## 0.1.2 — 2026-12-02

- The `/docs/api` page's `<script>` and `<style>` tags and the Stoplight Elements stylesheet `<link>` carry the request's Content Security Policy nonce (`laravel::view::csp_nonce()`, which laravel-csp sets) as `nonce="..."`, so a nonce-based policy no longer blocks them. Without a nonce, they have no `nonce` attribute.
- The `<body>`'s inline `style="height: 100vh; overflow-y: hidden"`, which a Content Security Policy blocks, moved into the page's stylesheet (with `!important`, so it still wins as the inline style did). The page looks the same.

## 0.1.1 — 2026-12-02

- The README said the document is OpenAPI 3.1.0; it is 3.1.2 (`OPENAPI_VERSION`), as Scramble's.

## 0.1.0 — 2026-12-02

First release.
