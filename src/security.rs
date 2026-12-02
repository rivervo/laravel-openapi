//! Security documentation: `MiddlewareAuthSecurityStrategy` and `SecurityScheme`.

use serde_json::{Map, Value, json};

use crate::config::str_is;
use crate::routes::ApiRoute;

/// An OpenAPI security scheme, as Scramble's `SecurityScheme`.
///
/// ```ignore
/// SecurityScheme::http("bearer");              // components.securitySchemes.http
/// SecurityScheme::api_key("header", "X-Key");  // components.securitySchemes.apiKey
/// SecurityScheme::http("bearer").as_name("sanctum");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SecurityScheme {
    /// The key of the scheme in `components.securitySchemes` and in `security`.
    pub scheme_name: String,
    /// The scheme object itself, such as `{"type": "http", "scheme": "bearer"}`.
    pub object: Map<String, Value>,
}

impl SecurityScheme {
    /// An `http` scheme, such as `bearer` or `basic`, named `http`.
    #[must_use]
    pub fn http(scheme: &str) -> Self {
        Self::http_with_format(scheme, "")
    }

    /// An `http` scheme with a `bearerFormat`, such as `JWT`, named `http`.
    #[must_use]
    pub fn http_with_format(scheme: &str, bearer_format: &str) -> Self {
        let mut object = Map::new();
        object.insert("type".into(), json!("http"));
        object.insert("scheme".into(), json!(scheme));
        if !bearer_format.is_empty() {
            object.insert("bearerFormat".into(), json!(bearer_format));
        }
        Self {
            scheme_name: "http".into(),
            object,
        }
    }

    /// An `apiKey` scheme sent in `in_` (`header`, `query` or `cookie`) as `name`, named `apiKey`.
    #[must_use]
    pub fn api_key(in_: &str, name: &str) -> Self {
        let mut object = Map::new();
        object.insert("type".into(), json!("apiKey"));
        object.insert("in".into(), json!(in_));
        object.insert("name".into(), json!(name));
        Self {
            scheme_name: "apiKey".into(),
            object,
        }
    }

    /// Renames the scheme, as Scramble's `as()`.
    #[must_use]
    pub fn as_name(mut self, name: impl Into<String>) -> Self {
        self.scheme_name = name.into();
        self
    }

    /// Sets the scheme's `description`.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.object
            .insert("description".into(), Value::String(description.into()));
        self
    }
}

/// Documents security from route middleware, as Scramble's `MiddlewareAuthSecurityStrategy`.
///
/// When at least one documented route has middleware matching one of [`middleware`](Self::middleware),
/// the scheme is applied to the whole document, and routes without such middleware are marked
/// public (`security: []`). Patterns match the full type names of the middleware, as `route:list
/// -v` prints them, with `*` as a wildcard.
#[derive(Debug, Clone, PartialEq)]
pub struct MiddlewareAuthSecurityStrategy {
    /// The middleware patterns. By default `*::Authenticate` and `*::AuthenticateVia<*>`, which
    /// match `laravel::auth::Authenticate` and `Authenticate::via::<G>()`, such as
    /// `laravel_sanctum::authenticate::<User>()`.
    pub middleware: Vec<String>,
    /// The scheme. `SecurityScheme::http("bearer")` by default.
    pub scheme: SecurityScheme,
}

impl Default for MiddlewareAuthSecurityStrategy {
    fn default() -> Self {
        Self {
            middleware: vec!["*::Authenticate".into(), "*::AuthenticateVia<*>".into()],
            scheme: SecurityScheme::http("bearer"),
        }
    }
}

impl MiddlewareAuthSecurityStrategy {
    /// The default strategy: bearer auth on routes with `Authenticate` middleware.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the middleware patterns.
    #[must_use]
    pub fn middleware(mut self, patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.middleware = patterns.into_iter().map(Into::into).collect();
        self
    }

    /// Replaces the scheme.
    #[must_use]
    pub fn scheme(mut self, scheme: SecurityScheme) -> Self {
        self.scheme = scheme;
        self
    }

    /// Whether the route has one of the middleware.
    #[must_use]
    pub fn route_has_middleware(&self, route: &ApiRoute) -> bool {
        route
            .middleware
            .iter()
            .any(|name| self.middleware.iter().any(|pattern| str_is(pattern, name)))
    }
}
