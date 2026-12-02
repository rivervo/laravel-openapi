//! The `/docs/api` page, the `/docs/api.json` document, and `RestrictedDocsAccess`.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::config::Section;
use laravel::container::Inject;
use laravel::http::{IntoResponse, Next, Request, Response, middleware};
use laravel::view::Html;

use crate::config::{ElementsConfig, OpenApiConfig};
use crate::generator::Generator;
use crate::routes::remembered;

const PAGE: &str = include_str!("../resources/views/docs.html");
const SYSTEM_THEME: &str = include_str!("../resources/views/system-theme.html");

const NOT_REMEMBERED: &str = "laravel-openapi doesn't know the application's routes: call \
     `laravel_openapi::remember_routes(&app)` in `main` before `app.run()`";

type GateFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>>;
type GateFn = dyn for<'a> Fn(&'a Request) -> GateFuture<'a> + Send + Sync;

/// Who may see the documentation outside the `local` environment: Scramble's `viewApiDocs`
/// gate. Set it with [`OpenApiServiceProvider::view_api_docs`](crate::OpenApiServiceProvider::view_api_docs).
#[derive(Clone, Default)]
pub struct DocsAccess(pub(crate) Option<Arc<GateFn>>);

impl DocsAccess {
    pub(crate) fn for_user<U, F, Fut>(gate: F) -> Self
    where
        U: Authenticatable + Send + 'static,
        F: Fn(U) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        let gate = Arc::new(gate);
        Self(Some(Arc::new(move |request: &Request| -> GateFuture<'_> {
            let gate = Arc::clone(&gate);
            Box::pin(async move {
                Ok(match request.user::<U>().await? {
                    Some(user) => gate(user).await,
                    None => false,
                })
            })
        })))
    }
}

/// Scramble's `RestrictedDocsAccess`: the documentation is open in the `local` environment, and
/// elsewhere only to users the `view_api_docs` gate allows. Others get a `403`.
#[middleware]
pub async fn restricted_docs_access(
    access: Inject<DocsAccess>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if laravel::config().app.env.is_local() {
        return Ok(next.run(request).await);
    }

    let allowed = match &access.0 {
        Some(gate) => gate(&request).await?,
        None => false,
    };
    if !allowed {
        laravel::abort!(403);
    }

    Ok(next.run(request).await)
}

/// `GET /docs/api.json`: the OpenAPI document.
pub async fn docs_json(generator: Inject<Generator>, config: Section<OpenApiConfig>) -> laravel::Result<Response> {
    let routes = remembered().ok_or_else(|| laravel::abort_with(500, NOT_REMEMBERED))?;
    let document = generator.generate(&config, &routes).to_json();

    Ok(Response::new(serde_json::to_string_pretty(&document)?).with_header("content-type", "application/json"))
}

/// `GET /docs/api`: the documentation page, rendered by Stoplight Elements.
pub async fn docs_ui(generator: Inject<Generator>, config: Section<OpenApiConfig>) -> laravel::Result<Response> {
    let routes = remembered().ok_or_else(|| laravel::abort_with(500, NOT_REMEMBERED))?;
    let document = generator.generate(&config, &routes).to_json();

    Ok(Html::raw(render_page(&config, &serde_json::to_string(&document)?)).into_response())
}

fn render_page(config: &OpenApiConfig, spec: &str) -> String {
    let elements = &config.elements;
    let title = config
        .ui_title
        .clone()
        .unwrap_or_else(|| format!("{} - API Docs", laravel::config().app.name));

    // ` nonce="..."` on the page's `<script>` and `<style>` tags when the request has a CSP nonce.
    let nonce = laravel::view::csp_nonce()
        .map(|nonce| format!(" nonce=\"{}\"", escape(&nonce)))
        .unwrap_or_default();
    let system_theme = if elements.theme == "system" {
        SYSTEM_THEME.replace("{{nonce}}", &nonce)
    } else {
        String::new()
    };

    PAGE.replace("{{nonce}}", &nonce)
        .replace("{{theme}}", &escape(&elements.theme))
        .replace("{{title}}", &escape(&title))
        .replace("{{attributes}}", &attributes(elements))
        .replace("{{system_theme}}", &system_theme)
        .replace("{{spec}}", &script_json(spec))
}

/// The `<elements-api>` attributes, leaving out empty and `false` options as Scramble's view does.
fn attributes(elements: &ElementsConfig) -> String {
    let options: [(&str, String); 6] = [
        ("hideTryIt", flag(elements.hide_try_it)),
        ("hideSchemas", flag(elements.hide_schemas)),
        ("logo", elements.logo.clone()),
        ("tryItCredentialsPolicy", elements.try_it_credentials_policy.clone()),
        ("layout", elements.layout.clone()),
        ("router", elements.router.clone()),
    ];

    options
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("    {key}=\"{}\"\n", escape(value)))
        .collect()
}

fn flag(value: bool) -> String {
    if value { "true".into() } else { String::new() }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// JSON that is safe inside `<script>`, as Blade's `@json` (`JSON_HEX_TAG | JSON_HEX_AMP | ...`).
fn script_json(json: &str) -> String {
    json.replace('<', "\\u003C")
        .replace('>', "\\u003E")
        .replace('&', "\\u0026")
        .replace('\'', "\\u0027")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_json_cannot_close_the_script() {
        assert_eq!(script_json(r#"{"a":"</script>"}"#), r#"{"a":"\u003C/script\u003E"}"#);
    }

    #[test]
    fn false_and_empty_options_are_left_out() {
        let attributes = attributes(&ElementsConfig::default());
        assert!(attributes.contains("tryItCredentialsPolicy=\"include\""));
        assert!(attributes.contains("router=\"hash\""));
        assert!(!attributes.contains("hideTryIt"));
        assert!(!attributes.contains("logo"));
    }
}
