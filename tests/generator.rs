//! The generated document. Ported where they map from Scramble's `GeneratorConfigTest`,
//! `ApiPathTest`, `ServersTest`, `OperationIdTest` and `MiddlewareAuthSecurityStrategyTest`.

mod common;

use laravel::testing::prelude::*;
use laravel_openapi::{ApiPath, MiddlewareAuthSecurityStrategy, OpenApiConfig, OpenApiServiceProvider, SecurityScheme};
use serde_json::json;

#[laravel::test(app = common::create)]
async fn documents_the_api_routes_with_the_prefix_stripped(app: Application) {
    let document = common::export(&app).await;

    assert_eq!(document["openapi"], "3.1.2");
    assert_eq!(document["info"], json!({ "title": "Acme", "version": "0.0.1" }));
    assert_eq!(document["servers"], json!([{ "url": "https://acme.test/api" }]));

    let paths: Vec<&String> = document["paths"].as_object().unwrap().keys().collect();
    assert_eq!(paths, ["/internal/stats", "/posts/{post}", "/users", "/users/{user}"]);
    assert!(document["paths"]["/users"]["get"].is_object());
    assert!(document["paths"]["/users"]["post"].is_object());
    assert!(document["paths"]["/users"].get("head").is_none());
}

#[laravel::test(app = common::create)]
async fn declared_operations_describe_parameters_bodies_and_responses(app: Application) {
    let document = common::export(&app).await;
    let paths = &document["paths"];

    assert_eq!(
        paths["/users"]["get"],
        json!({
            "operationId": "users.index",
            "summary": "List users",
            "tags": ["Users"],
            "parameters": [
                { "name": "search", "in": "query", "description": "Only users whose email contains this text.", "schema": { "type": ["string", "null"] } },
                { "name": "page", "in": "query", "required": true, "schema": { "type": "integer", "format": "uint32", "minimum": 0 } },
            ],
            "responses": {
                "200": {
                    "description": "",
                    "content": { "application/json": { "schema": { "type": "array", "items": { "$ref": "#/components/schemas/User" } } } },
                },
            },
        })
    );

    let store = &paths["/users"]["post"];
    assert_eq!(store["description"], "Creates a user from an email address.");
    assert_eq!(
        store["requestBody"],
        json!({ "required": true, "content": { "application/json": { "schema": { "$ref": "#/components/schemas/StoreUser" } } } })
    );
    assert_eq!(store["responses"]["201"]["description"], "The new user");

    assert_eq!(
        paths["/users/{user}"]["get"]["parameters"],
        json!([{ "name": "user", "in": "path", "required": true, "description": "The user's ID.", "schema": { "type": "integer", "format": "uint64", "minimum": 0 } }])
    );
    assert_eq!(paths["/users/{user}"]["delete"]["deprecated"], true);
    assert_eq!(
        paths["/users/{user}"]["delete"]["responses"],
        json!({ "204": { "description": "Deleted" } })
    );

    let schemas = &document["components"]["schemas"];
    assert_eq!(schemas["User"]["description"], "A user of the API.");
    assert_eq!(schemas["User"]["required"], json!(["id", "email"]));
    assert!(schemas["StoreUser"].is_object());
}

#[laravel::test(app = common::create)]
async fn undeclared_routes_get_their_path_parameters_tags_and_ids(app: Application) {
    let document = common::export(&app).await;

    assert_eq!(
        document["paths"]["/posts/{post}"]["get"],
        json!({
            "operationId": "posts.index",
            "tags": ["Posts"],
            "parameters": [{ "name": "post", "in": "path", "required": true, "schema": { "type": "string" } }],
        })
    );
    assert_eq!(
        document["paths"]["/internal/stats"]["get"]["operationId"],
        "internal.stats"
    );
}

#[laravel::test]
async fn api_path_includes_and_excludes() {
    let app = common::configure()
        .with_config(|config, _| {
            config.section_mut::<OpenApiConfig>().api_path = ApiPath::new("api").exclude("api/internal");
        })
        .create();
    let document = common::export(&app).await;
    assert!(document["paths"].get("/internal/stats").is_none());

    let app = common::configure()
        .with_config(|config, _| {
            config.section_mut::<OpenApiConfig>().api_path = ApiPath::includes(["api", "nothing"]);
        })
        .create();
    let document = common::export(&app).await;
    assert_eq!(document["servers"], json!([{ "url": "https://acme.test" }]));
    assert!(document["paths"]["/api/users"].is_object());
}

#[laravel::test]
async fn info_servers_and_domain_come_from_the_config() {
    let app = common::configure()
        .with_envs([("API_VERSION", "2.1.0")])
        .with_config(|config, _| {
            let openapi = config.section_mut::<OpenApiConfig>();
            openapi.ui_title = Some("Acme API".into());
            openapi.info_description = "The Acme API.".into();
            openapi.servers = Some(vec![
                ("Live".into(), "api".into()),
                ("Prod".into(), "https://acme.com/api".into()),
            ]);
        })
        .create();
    let document = common::export(&app).await;

    assert_eq!(
        document["info"],
        json!({ "title": "Acme API", "version": "2.1.0", "description": "The Acme API." })
    );
    assert_eq!(
        document["servers"],
        json!([
            { "url": "https://acme.test/api", "description": "Live" },
            { "url": "https://acme.com/api", "description": "Prod" },
        ])
    );

    let app = common::configure()
        .with_config(|config, _| {
            config.section_mut::<OpenApiConfig>().api_domain = Some("api.acme.test".into());
        })
        .create();
    let document = common::export(&app).await;
    assert_eq!(document["servers"], json!([{ "url": "https://api.acme.test/api" }]));
    assert!(document.get("paths").is_none(), "no route is on that domain");
}

#[laravel::test]
async fn the_security_strategy_secures_the_document_and_marks_public_routes() {
    let app = common::configure()
        .with_config(|config, _| {
            config.section_mut::<OpenApiConfig>().security_strategy = Some(MiddlewareAuthSecurityStrategy::new());
        })
        .create();
    let document = common::export(&app).await;

    assert_eq!(document["security"], json!([{ "http": [] }]));
    assert_eq!(
        document["components"]["securitySchemes"],
        json!({ "http": { "type": "http", "scheme": "bearer" } })
    );
    assert!(document["paths"]["/users/{user}"]["delete"].get("security").is_none());
    assert_eq!(document["paths"]["/users"]["get"]["security"], json!([]));
}

#[laravel::test]
async fn the_security_strategy_does_nothing_without_authenticated_routes() {
    let app = common::configure()
        .with_config(|config, _| {
            let openapi = config.section_mut::<OpenApiConfig>();
            openapi.security_strategy = Some(MiddlewareAuthSecurityStrategy::new());
            openapi.api_path = ApiPath::new("api/posts");
        })
        .create();
    let document = common::export(&app).await;

    assert!(document.get("security").is_none());
    assert!(document["paths"]["/{post}"]["get"].get("security").is_none());
}

#[laravel::test]
async fn transformers_filters_and_exclusions() {
    let provider = common::provider()
        .operation(common::handlers::internal::stats, |operation| operation.exclude())
        .operation(common::handlers::posts::index, |operation| {
            operation.operation_id("listPosts").tag("Blog").unauthenticated()
        })
        .with_operation_transformers(|operation, route| {
            if route.handler.ends_with("::store") {
                operation.extensions.insert("x-internal".into(), json!(true));
            }
        })
        .with_document_transformers(|document| {
            document.secure(SecurityScheme::api_key("header", "X-Key"));
        });
    let app = common::configure_with(provider).create();
    let document = common::export(&app).await;

    assert!(document["paths"].get("/internal/stats").is_none());
    let posts = &document["paths"]["/posts/{post}"]["get"];
    assert_eq!(posts["operationId"], "listPosts");
    assert_eq!(posts["tags"], json!(["Blog"]));
    assert_eq!(posts["security"], json!([]));
    assert_eq!(document["paths"]["/users"]["post"]["x-internal"], true);
    assert_eq!(document["security"], json!([{ "apiKey": [] }]));

    let provider = OpenApiServiceProvider::new().routes(|route| route.uri.starts_with("/api/users"));
    let app = common::configure_with(provider).create();
    let document = common::export(&app).await;
    let paths: Vec<&String> = document["paths"].as_object().unwrap().keys().collect();
    assert_eq!(paths, ["/users", "/users/{user}"]);
}

#[laravel::test]
async fn operation_ids_stay_unique() {
    let provider = common::provider()
        .operation(common::handlers::users::index, |operation| {
            operation.operation_id("same")
        })
        .operation(common::handlers::posts::index, |operation| {
            operation.operation_id("same")
        });
    let app = common::configure_with(provider).create();
    let document = common::export(&app).await;

    // Two operations declare `same`, so both fall back to their handlers' names.
    assert_eq!(document["paths"]["/users"]["get"]["operationId"], "users.index");
    assert_eq!(document["paths"]["/posts/{post}"]["get"]["operationId"], "posts.index");
}

#[laravel::test(app = common::create)]
async fn leaves_out_the_api_fallback_laravel_registers(app: Application) {
    // Laravel Rust answers unknown API URIs with this fallback; Laravel has no such route.
    assert!(
        app.routes()
            .iter()
            .any(|route| route.uri == "/api/{fallback}" && route.handler == "laravel::routing::table::not_found")
    );

    let document = common::export(&app).await;

    assert!(document["paths"].get("/{fallback}").is_none());
}
