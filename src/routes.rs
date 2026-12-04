//! The routes the document is generated from.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::Application;
use laravel::config::Config;
use laravel::routing::RouteInfo;

/// A route of the application's route table, as `route:list --json` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiRoute {
    /// The HTTP methods, such as `["GET", "HEAD"]`, or `["ANY"]`.
    pub methods: Vec<String>,
    /// The URI pattern, such as `/api/users/{user}`.
    pub uri: String,
    /// The domain pattern, or `None` for routes on any host.
    pub domain: Option<String>,
    /// The path of the handler, such as `app::http::handlers::users::show`.
    pub handler: String,
    /// The full type names of the route's middleware, outermost first.
    pub middleware: Vec<String>,
}

impl From<&RouteInfo> for ApiRoute {
    fn from(route: &RouteInfo) -> Self {
        Self {
            methods: route.methods.clone(),
            uri: route.uri.clone(),
            domain: route.domain.clone(),
            handler: route.handler.clone(),
            middleware: route.middleware.clone(),
        }
    }
}

impl ApiRoute {
    /// A route, for tests and for documents built from routes of your own.
    pub fn new(methods: &[&str], uri: impl Into<String>, handler: impl Into<String>) -> Self {
        Self {
            methods: methods.iter().map(|method| (*method).to_owned()).collect(),
            uri: uri.into(),
            domain: None,
            handler: handler.into(),
            middleware: Vec::new(),
        }
    }

    /// The method the operation documents: the first one, as Scramble's `methods()[0]`. `ANY`
    /// documents `get`, as Laravel lists `GET` first for `Route::any`.
    #[must_use]
    pub fn method(&self) -> String {
        match self.methods.first().map(String::as_str) {
            None | Some("ANY") => "get".to_owned(),
            Some(method) => method.to_ascii_lowercase(),
        }
    }

    /// Whether the handler is a closure rather than a named function.
    #[must_use]
    pub fn is_closure(&self) -> bool {
        self.handler.contains("{{closure}}")
    }
}

type Snapshots = Mutex<Vec<(usize, Arc<Vec<ApiRoute>>)>>;

static SNAPSHOTS: Snapshots = Mutex::new(Vec::new());

fn key(config: &Config) -> usize {
    std::ptr::from_ref(config) as usize
}

/// Remembers the application's route table so `/docs/api` and `/docs/api.json` can document it.
///
/// Laravel Rust 0.2 gives the route table to console commands (`openapi:export` reads it
/// itself), but not to request handlers. Call this once in `main`, after creating the
/// application and before running it:
///
/// ```ignore
/// fn main() -> std::process::ExitCode {
///     let app = app::configure().create();
///     laravel_openapi::remember_routes(&app);
///     app.run()
/// }
/// ```
///
/// The routes are kept per application, so tests that create several applications don't mix
/// them up.
pub fn remember_routes(app: &Application) {
    let routes: Vec<ApiRoute> = app.routes().iter().map(ApiRoute::from).collect();
    let key = key(app.config());
    let mut snapshots = SNAPSHOTS.lock().unwrap_or_else(PoisonError::into_inner);
    snapshots.retain(|(existing, _)| *existing != key);
    snapshots.push((key, Arc::new(routes)));
}

/// The routes [`remember_routes`] kept for the current application.
pub(crate) fn remembered() -> Option<Arc<Vec<ApiRoute>>> {
    let config = laravel::config();
    SNAPSHOTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(existing, _)| *existing == key(&config))
        .map(|(_, routes)| Arc::clone(routes))
}
