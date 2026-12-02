//! `/docs/api`, `/docs/api.json` and `RestrictedDocsAccess`.

mod common;

use laravel::testing::prelude::*;
use laravel_openapi::{OpenApiConfig, remember_routes};

fn local() -> Application {
    let app = common::configure().with_envs([("APP_ENV", "local")]).create();
    remember_routes(&app);
    app
}

#[laravel::test(app = local)]
async fn the_document_route_serves_the_same_document_as_the_export(app: Application) {
    let response = app.get("/docs/api.json").await;
    response.assert_ok().assert_header("content-type", "application/json");

    assert_eq!(response.json(), common::export(&app).await);
    assert!(
        response.text().contains("\n  \"openapi\""),
        "pretty printed, as Scramble's JSON_PRETTY_PRINT"
    );
}

#[laravel::test(app = local)]
async fn the_ui_route_renders_stoplight_elements(app: Application) {
    let response = app.get("/docs/api").await;
    response.assert_ok();

    let page = response.text();
    assert!(page.contains("<title>Acme - API Docs</title>"));
    assert!(page.contains("https://unpkg.com/@stoplight/elements@8.4.2/web-components.min.js"));
    assert!(page.contains("router=\"hash\""));
    assert!(page.contains("docs.apiDescriptionDocument = {\"openapi\":\"3.1.2\""));
    assert!(!page.contains("prefers-color-scheme"));
}

#[laravel::test]
async fn the_ui_uses_the_title_and_the_system_theme() {
    let app = common::configure()
        .with_envs([("APP_ENV", "local")])
        .with_config(|config, _| {
            let openapi = config.section_mut::<OpenApiConfig>();
            openapi.ui_title = Some("Acme <API>".into());
            openapi.elements.theme = "system".into();
            openapi.elements.hide_try_it = true;
        })
        .create();
    remember_routes(&app);

    let page = app.get("/docs/api").await.text();
    assert!(page.contains("<title>Acme &lt;API&gt;</title>"));
    assert!(page.contains("data-theme=\"system\""));
    assert!(page.contains("hideTryIt=\"true\""));
    assert!(page.contains("prefers-color-scheme"));
}

/// Sets the request's CSP nonce from an `x-csp-nonce` header, as an application's CSP middleware
/// would.
#[derive(Debug, Clone, Copy)]
struct CspNonce;

impl laravel::http::Middleware for CspNonce {
    async fn handle(
        &self,
        request: laravel::http::Request,
        next: laravel::http::Next,
    ) -> laravel::Result<laravel::http::Response> {
        if let Some(nonce) = request.header("x-csp-nonce") {
            laravel::view::use_csp_nonce(nonce.to_owned());
        }
        Ok(next.run(request).await)
    }
}

#[laravel::test]
async fn the_ui_tags_carry_the_csp_nonce() {
    let app = common::configure()
        .with_envs([("APP_ENV", "local")])
        .with_config(|config, _| {
            config.section_mut::<OpenApiConfig>().elements.theme = "system".into();
        })
        .with_middleware(|middleware, _| {
            middleware.append(CspNonce);
        })
        .create();
    remember_routes(&app);

    let page = app.get("/docs/api").header("x-csp-nonce", "r4nd\"om<").await.text();
    let nonce = " nonce=\"r4nd&quot;om&lt;\"";
    assert!(page.contains(&format!(
        "<script{nonce} src=\"https://unpkg.com/@stoplight/elements@8.4.2/web-components.min.js\"></script>"
    )));
    assert_eq!(page.matches(&format!("<script{nonce}>")).count(), 3);
    assert_eq!(page.matches(&format!("<style{nonce}>")).count(), 1);
    assert!(!page.contains("<script>"));
    assert!(!page.contains("<style>"));
    assert!(page.contains(&format!(
        "<link rel=\"stylesheet\" href=\"https://unpkg.com/@stoplight/elements@8.4.2/styles.min.css\"{nonce}>"
    )));

    let page = app.get("/docs/api").await.text();
    assert!(!page.contains("nonce"));
    assert!(
        page.contains("<script src=\"https://unpkg.com/@stoplight/elements@8.4.2/web-components.min.js\"></script>")
    );
    assert_eq!(page.matches("<script>").count(), 3);
    assert_eq!(page.matches("<style>").count(), 1);
    assert!(
        page.contains("<link rel=\"stylesheet\" href=\"https://unpkg.com/@stoplight/elements@8.4.2/styles.min.css\">")
    );
}

#[laravel::test(app = local)]
async fn the_ui_has_no_inline_styles(app: Application) {
    let page = app.get("/docs/api").await.text();
    assert!(page.contains("<body>\n"));
    assert!(!page.contains(" style="));
    assert!(page.contains("body { height: 100vh !important; overflow-y: hidden !important; }"));
}

#[laravel::test(app = common::create)]
async fn the_docs_are_forbidden_outside_local_without_a_gate(app: Application) {
    app.get("/docs/api").await.assert_status(403);
    app.get("/docs/api.json").await.assert_status(403);
}

#[laravel::test]
async fn the_routes_must_be_remembered() {
    let app = common::configure().with_envs([("APP_ENV", "local")]).create();

    app.get("/docs/api.json").await.assert_status(500);
}

#[laravel::test]
async fn default_routes_can_be_ignored() {
    let app = common::configure_with(common::provider().ignore_default_routes())
        .with_envs([("APP_ENV", "local")])
        .create();
    remember_routes(&app);

    app.get("/docs/api.json").await.assert_status(404);
}
