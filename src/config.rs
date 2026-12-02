//! The package's configuration section: `config/scramble.php`.

use laravel::config::Section;

use crate::security::MiddlewareAuthSecurityStrategy;

/// The package's settings, the keys of Scramble's `config/scramble.php`.
///
/// Like `config/scramble.php`, the section reads one environment variable, `API_VERSION`. Change
/// any other field in your application's `with_config` callback:
///
/// ```ignore
/// use laravel_openapi::{ApiPath, OpenApiConfig};
///
/// Application::configure()
///     .with_config(|config, _| {
///         let openapi = config.section_mut::<OpenApiConfig>();
///         openapi.api_path = ApiPath::new("api").exclude("api/internal");
///         openapi.info_description = "The Acme API.".into();
///     })
/// ```
#[derive(Debug, Clone, Section)]
pub struct OpenApiConfig {
    /// Which routes to document: `api_path`. `api` by default.
    ///
    /// Without `*`, a pattern matches path segments (`api` matches `api` and `api/users`, not
    /// `apiary`). With `*`, the pattern is a wildcard, as `Str::is` (`api/v*`).
    ///
    /// One include without `*` makes the default server `/{include}` and strips it from the
    /// paths (`/users`). Several includes, or a wildcard, make the server `/` and keep full paths
    /// (`/api/users`).
    #[section(default = ApiPath::new("api"))]
    pub api_path: ApiPath,

    /// Your API's domain: `api_domain`. `None` documents the routes of every domain and builds
    /// the server URL from `APP_URL`.
    pub api_domain: Option<String>,

    /// Where `openapi:export` writes the document: `export_path`. `api.json` by default.
    #[section(default = "api.json".to_owned())]
    pub export_path: String,

    /// The API's version: `info.version`, from `API_VERSION`. `0.0.1` by default.
    #[env("API_VERSION", default = "0.0.1")]
    pub info_version: String,

    /// The description on the home page of the documentation: `info.description`.
    #[section(default = String::new())]
    pub info_description: String,

    /// The document's and the page's title: `ui.title`. `APP_NAME` when `None`.
    pub ui_title: Option<String>,

    /// The Stoplight Elements options of `/docs/api`: `renderers.elements`.
    #[section(default = ElementsConfig::default())]
    pub elements: ElementsConfig,

    /// The API's servers, as `(description, url)` pairs: `servers`. When `None`, one server is
    /// made from `api_path` and `api_domain`. A relative URL is made absolute with `APP_URL` (or
    /// the request's host), as Laravel's `url()` does.
    pub servers: Option<Vec<(String, String)>>,

    /// Documents security from route middleware: `security_strategy`. `None` (disabled) by
    /// default, as in Scramble.
    pub security_strategy: Option<MiddlewareAuthSecurityStrategy>,
}

/// The `api_path` setting: the route prefixes to include and exclude.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiPath {
    /// The prefixes or wildcard patterns to document. Empty documents every route.
    pub include: Vec<String>,
    /// The prefixes or wildcard patterns to leave out.
    pub exclude: Vec<String>,
}

impl ApiPath {
    /// Includes one prefix, as `'api_path' => 'api'`. An empty prefix includes every route.
    pub fn new(include: impl Into<String>) -> Self {
        Self::includes([include])
    }

    /// Includes several prefixes, as `'api_path' => ['include' => [...]]`.
    pub fn includes(includes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            include: normalize(includes),
            exclude: Vec::new(),
        }
    }

    /// Also leaves out a prefix, as `'exclude' => [...]`.
    #[must_use]
    pub fn exclude(mut self, exclude: impl Into<String>) -> Self {
        self.exclude.extend(normalize([exclude]));
        self
    }

    /// Whether a route URI, such as `api/users`, is documented.
    #[must_use]
    pub fn matches(&self, uri: &str) -> bool {
        let uri = uri.trim_matches('/');
        if !self.include.is_empty() && !matches_any(uri, &self.include) {
            return false;
        }

        !matches_any(uri, &self.exclude)
    }

    /// The URI without the single include prefix, as the document's paths show it.
    #[must_use]
    pub fn strip_prefix(&self, uri: &str) -> String {
        let uri = uri.trim_matches('/');
        if !self.uses_single_base() {
            return uri.to_owned();
        }

        uri.strip_prefix(self.include[0].as_str())
            .unwrap_or(uri)
            .trim_matches('/')
            .to_owned()
    }

    /// The path of the default server: the single include prefix, or empty.
    #[must_use]
    pub fn server_path(&self) -> &str {
        if self.uses_single_base() { &self.include[0] } else { "" }
    }

    fn uses_single_base(&self) -> bool {
        self.include.len() == 1 && !self.include[0].contains('*')
    }
}

fn normalize(prefixes: impl IntoIterator<Item = impl Into<String>>) -> Vec<String> {
    prefixes
        .into_iter()
        .map(Into::into)
        .map(|prefix| prefix.trim_matches('/').to_owned())
        .filter(|prefix| !prefix.is_empty())
        .collect()
}

fn matches_any(uri: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        if pattern.contains('*') {
            str_is(pattern, uri)
        } else {
            uri == pattern || uri.starts_with(&format!("{pattern}/"))
        }
    })
}

/// Laravel's `Str::is`: `*` matches any text, everything else matches itself.
pub(crate) fn str_is(pattern: &str, value: &str) -> bool {
    if pattern == value {
        return true;
    }

    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return false;
    }

    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !value.starts_with(first) || !value[first.len()..].ends_with(last) {
        return false;
    }

    let mut rest = &value[first.len()..value.len() - last.len()];
    for part in &parts[1..parts.len() - 1] {
        match rest.find(part) {
            Some(index) => rest = &rest[index + part.len()..],
            None => return false,
        }
    }

    value.len() >= first.len() + last.len()
}

/// The Stoplight Elements options: `renderers.elements`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementsConfig {
    /// `light`, `dark` or `system`. `light` by default.
    pub theme: String,
    /// Hides the "Try It" panel.
    pub hide_try_it: bool,
    /// Hides the schemas in the sidebar.
    pub hide_schemas: bool,
    /// The URL of a logo for the sidebar.
    pub logo: String,
    /// `omit`, `include` or `same-origin`. `include` by default.
    pub try_it_credentials_policy: String,
    /// `sidebar`, `responsive` or `stacked`. `responsive` by default.
    pub layout: String,
    /// `history`, `hash`, `memory` or `static`. `hash` by default.
    pub router: String,
}

impl Default for ElementsConfig {
    fn default() -> Self {
        Self {
            theme: "light".into(),
            hide_try_it: false,
            hide_schemas: false,
            logo: String::new(),
            try_it_credentials_policy: "include".into(),
            layout: "responsive".into(),
            router: "hash".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_matches_whole_segments() {
        let path = ApiPath::new("api");
        assert!(path.matches("api"));
        assert!(path.matches("/api/users"));
        assert!(!path.matches("apiary"));
        assert_eq!(path.strip_prefix("/api/users/{user}"), "users/{user}");
        assert_eq!(path.server_path(), "api");
    }

    #[test]
    fn excludes_and_wildcards() {
        let path = ApiPath::new("api").exclude("api/internal");
        assert!(path.matches("api/users"));
        assert!(!path.matches("api/internal/stats"));

        let path = ApiPath::new("api/v*");
        assert!(path.matches("api/v1/users"));
        assert!(!path.matches("api/users"));
        assert_eq!(path.strip_prefix("api/v1/users"), "api/v1/users");
        assert_eq!(path.server_path(), "");

        let path = ApiPath::includes(["api", "webhooks"]);
        assert!(path.matches("webhooks/stripe"));
        assert_eq!(path.strip_prefix("api/users"), "api/users");
    }

    #[test]
    fn str_is_matches_like_laravel() {
        assert!(str_is(
            "*::Authenticate",
            "laravel_http::auth::middleware::Authenticate"
        ));
        assert!(!str_is(
            "*::Authenticate",
            "laravel_http::auth::middleware::AuthenticateVia<G>"
        ));
        assert!(str_is("*::AuthenticateVia<*>", "a::AuthenticateVia<b::Guard<c::User>>"));
        assert!(str_is("a*b*c", "abc"));
        assert!(!str_is("a*a", "a"));
    }
}
