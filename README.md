# OpenAPI for Laravel Rust

`laravel-openapi` generates [OpenAPI 3.1](https://spec.openapis.org/oas/v3.1.2) documentation for [Laravel Rust](https://crates.io/crates/laravel-rust) APIs. It is a port of [dedoc/scramble](https://github.com/dedoc/scramble): the document is built from your route table, served at `/docs/api.json`, rendered with [Stoplight Elements](https://stoplight.io/open-source/elements) at `/docs/api`, and exported with `openapi:export`.

> [!NOTE]
> This is a community package maintained by [Rivervo](https://github.com/rivervo), inspired by and ported from Scramble **v0.13.55**. It is not affiliated with Dedoc or an official Scramble package. It keeps Scramble's configuration keys, routes, command, security strategy and transformers, with Rust naming.

- [What is inferred and what you declare](#what-is-inferred-and-what-you-declare)
- [Installation](#installation)
- [Describing operations](#describing-operations)
- [Configuration](#configuration)
- [Which routes are documented](#which-routes-are-documented)
- [Security](#security)
- [Access to the documentation](#access-to-the-documentation)
- [Transformers](#transformers)
- [Exporting the document](#exporting-the-document)
- [Testing](#testing)
- [Differences from Scramble](#differences-from-scramble)
- [Not yet ported (planned for a later release)](#not-yet-ported-planned-for-a-later-release)
- [License](#license)

## What is inferred and what you declare

Scramble reads your PHP code by static analysis and infers request and response types from validation rules, form requests, resources and return statements. Rust has no such analysis at runtime, so this package splits the work:

**Inferred from the route table, with nothing to write:**

- every route under `api_path` (by default `api`), with its method and path;
- path parameters from the URI: `/users/{user}` documents `user` as a required string. An optional `{post?}` is documented as `{post}`, since OpenAPI path parameters are always required;
- the operation ID and the tag from the handler's path, as Scramble uses the controller: `app::http::handlers::users::store` is tagged `Users` and gets the ID `users.store`;
- security from route middleware, when you turn on the [security strategy](#security);
- the servers, from `api_path`, `api_domain` and `APP_URL`.

**Declared by you, per handler:** request bodies, query parameters, typed path parameters, responses, summaries and descriptions. Types are described with [`schemars`](https://crates.io/crates/schemars) by deriving `JsonSchema` next to `Deserialize` or `Serialize`, and doc comments on types and fields become schema descriptions. A route you don't declare is still documented, without bodies or response schemas.

## Installation

Add the crate to your application:

```shell
cargo add laravel-openapi
```

Register the service provider in `src/app.rs`:

```rust
use laravel_openapi::OpenApiServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(OpenApiServiceProvider::new());
    })
```

Laravel Rust 0.2 gives the route table to console commands but not to request handlers. So that `/docs/api` can see your routes, remember them in `main` after creating the application:

```rust
fn main() -> std::process::ExitCode {
    let app = app::configure().create();
    laravel_openapi::remember_routes(&app);
    app.run()
}
```

Open `/docs/api` in the `local` environment to see the documentation. There are no tables to migrate.

## Describing operations

Declare what Scramble would infer, on the provider, by handler:

```rust
use laravel_openapi::{OpenApiServiceProvider, schemars::JsonSchema};

/// A user of the API.
#[derive(Serialize, JsonSchema)]
pub struct User {
    pub id: u64,
    /// The user's email address.
    pub email: String,
}

/// The input of `POST /api/users`.
#[derive(Deserialize, JsonSchema)]
pub struct StoreUser {
    pub email: String,
    pub name: Option<String>,
}

OpenApiServiceProvider::new()
    .operation(users::index, |operation| {
        operation.summary("List users").query::<UserFilters>().response::<Vec<User>>(200)
    })
    .operation(users::store, |operation| {
        operation
            .summary("Create a user")
            .description("Creates a user from an email address.")
            .body::<StoreUser>()
            .response_with::<User>(201, "The new user")
    })
    .operation(users::destroy, |operation| operation.empty_response(204, "Deleted").deprecated())
```

| Method | Scramble equivalent |
|---|---|
| `summary`, `description` | the PHPDoc summary and description |
| `operation_id` | `#[Endpoint(operationId: ...)]` |
| `tag` | `#[Group]` |
| `deprecated` | `@deprecated` |
| `unauthenticated` | `@unauthenticated` |
| `exclude` | `#[ExcludeRouteFromDocs]` |
| `path::<T>()` | typed route parameters |
| `query::<T>()` | validation rules of a `GET` request: one query parameter per field |
| `body::<T>()`, `body_as::<T>(media_type)` | validation rules and form requests: the request body |
| `response::<T>(status)`, `response_with::<T>(status, description)` | inferred return types, resources and `@response` |
| `empty_response(status, description)` | a response without a body |

Use the same `schemars` version as the package; it's re-exported as `laravel_openapi::schemars`.

## Configuration

The settings are the keys of Scramble's `config/scramble.php`. Like Scramble, only the API version reads an environment variable:

| Setting | Default | Scramble key |
|---|---|---|
| `api_path` | `ApiPath::new("api")` | `api_path` |
| `api_domain` | `None` | `api_domain` |
| `export_path` | `api.json` | `export_path` |
| `info_version` | `API_VERSION`, or `0.0.1` | `info.version` |
| `info_description` | empty | `info.description` |
| `ui_title` | `APP_NAME` | `ui.title` |
| `elements` | theme `light`, router `hash`, `tryItCredentialsPolicy` `include` | `renderers.elements` (`ui.*` in Scramble's view) |
| `servers` | one server from `api_path` and `api_domain` | `servers` |
| `security_strategy` | `None` | `security_strategy` |

Change them in your application's `with_config` callback:

```rust
use laravel_openapi::{ApiPath, OpenApiConfig};

Application::configure()
    .with_config(|config, _| {
        let openapi = config.section_mut::<OpenApiConfig>();
        openapi.api_path = ApiPath::new("api").exclude("api/internal");
        openapi.info_description = "The Acme API.".into();
    })
```

## Which routes are documented

`api_path` decides, as in Scramble. Without `*`, a pattern matches whole path segments: `api` matches `api/users` but not `apiary`. With `*`, it's a wildcard (`api/v*`). With a single include without `*`, the server is `/{include}` and the paths are shown without it (`/users`). With several includes or a wildcard, the server is `/` and the paths stay full.

To choose routes yourself, replace the filter, as `Scramble::routes()`:

```rust
OpenApiServiceProvider::new().routes(|route| route.uri.starts_with("/api/v2"))
```

## Security

Turn on the middleware strategy to document authentication, as Scramble's `MiddlewareAuthSecurityStrategy`:

```rust
use laravel_openapi::{MiddlewareAuthSecurityStrategy, SecurityScheme};

openapi.security_strategy = Some(MiddlewareAuthSecurityStrategy::new());
```

When a documented route has authentication middleware (`Authenticate`, or `Authenticate::via::<G>()` such as Sanctum's), the scheme, bearer auth by default, applies to the document, and routes without it are marked public. Choose another scheme with `.scheme(SecurityScheme::api_key("header", "X-Api-Key"))`, or other middleware with `.middleware(["*::MyAuth"])`.

## Access to the documentation

As in Scramble, `/docs/api` and `/docs/api.json` are open in the `local` environment only. Elsewhere, allow users with the `viewApiDocs` gate:

```rust
OpenApiServiceProvider::new().view_api_docs(|user: User| async move { user.is_admin })
```

`ignore_default_routes()` leaves both routes out, so you can register `docs_ui` and `docs_json` on routes of your own.

### Content Security Policy

When the request has a CSP nonce, the UI page's `<script>` and `<style>` tags carry it as `nonce="..."`, including the `<script>` and the stylesheet `<link>` that load Stoplight Elements (as Laravel's Vite helper does for stylesheets). Without one, they have no `nonce` attribute. The nonce is Laravel Rust's per-request [`laravel::view::csp_nonce()`](https://docs.rs/laravel-rust/latest/laravel/view/fn.csp_nonce.html), which [laravel-csp](https://crates.io/crates/laravel-csp)'s middleware sets, or `laravel::view::use_csp_nonce(..)` in your own middleware. Scramble has no nonce setting.

Scramble's inline `style` on the `<body>` is in the page's stylesheet instead, so the page has no inline styles. Stoplight Elements may add styles of its own at runtime; check your browser's console under a strict policy.

## Transformers

Change the document or each operation after they're generated, as Scramble's transformers:

```rust
OpenApiServiceProvider::new()
    .with_document_transformers(|document| {
        document.secure(SecurityScheme::http("bearer"));
    })
    .with_operation_transformers(|operation, route| {
        // ...
    })
```

## Exporting the document

```shell
laravel openapi:export                 # writes export_path (api.json)
laravel openapi:export --path=docs.json
laravel openapi:export --stdout
```

`scramble:export` is an alias, so scripts written for Scramble keep working.

## Testing

The package's tests port Scramble's tests where they map (configuration, paths, servers, operation IDs, middleware security, export):

```shell
cargo test
```

## Differences from Scramble

- **Request and response types are declared, not inferred.** See [What is inferred and what you declare](#what-is-inferred-and-what-you-declare).
- **`remember_routes(&app)` is needed in `main`** for the web routes, because Laravel Rust 0.2 doesn't give the route table to handlers.
- **Schemas come from `schemars`**, so they follow serde attributes (`rename`, `skip`, `flatten` and so on).
- **The generated document says `"openapi": "3.1.2"`** (`laravel_openapi::OPENAPI_VERSION`), as Scramble 0.13.55's does.

## Not yet ported (planned for a later release)

- **Several APIs** (`Scramble::registerApi`): the `--api` option of `openapi:export` accepts only `default`.
- **Automatic error responses** (`401`, `403`, `404`, `422` from middleware, authorization, model binding and validation) that Scramble adds.
- **Pagination responses** for the framework's paginators, and **Scalar** as an alternative UI.
- **Extensions** (custom type-to-schema and operation extensions) beyond the transformers above.

## License

OpenAPI for Laravel Rust is open-sourced software licensed under the [MIT license](LICENSE.md). The documentation page template comes from Scramble, © dedoc, MIT.
