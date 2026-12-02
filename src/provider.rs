//! The package's service provider: `OpenApiServiceProvider`.

use std::future::Future;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::routing::RouteHandler;

use crate::document::Document;
use crate::generator::Generator;
use crate::http::{DocsAccess, docs_json, docs_ui, restricted_docs_access};
use crate::operation::{Operation, OperationDocs};
use crate::routes::ApiRoute;

/// Registers the configuration, the `/docs/api` and `/docs/api.json` routes, the
/// `openapi:export` command, and what you declare about your API.
///
/// ```ignore
/// use laravel_openapi::OpenApiServiceProvider;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(
///             OpenApiServiceProvider::new()
///                 .view_api_docs(|user: User| async move { user.is_admin })
///                 .operation(users::store, |operation| operation.body::<StoreUser>().response::<User>(201)),
///         );
///     })
/// ```
#[derive(Clone, Default)]
pub struct OpenApiServiceProvider {
    generator: Generator,
    access: DocsAccess,
    ignores_default_routes: bool,
}

impl OpenApiServiceProvider {
    /// Creates the provider.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares what Scramble would infer about a handler's operation: its request and response
    /// types, title, tags and so on. See [`OperationDocs`].
    #[must_use]
    pub fn operation<H, T>(mut self, handler: H, declare: impl FnOnce(OperationDocs) -> OperationDocs) -> Self
    where
        H: RouteHandler<T>,
    {
        let name = std::any::type_name::<H>().to_owned();
        drop(handler);
        let docs = self.generator.operations.remove(&name).unwrap_or_default();
        self.generator.operations.insert(name, declare(docs));
        self
    }

    /// Replaces the default route filter (`api_path` and `api_domain`), as `Scramble::routes()`.
    #[must_use]
    pub fn routes(mut self, filter: impl Fn(&ApiRoute) -> bool + Send + Sync + 'static) -> Self {
        self.generator.route_filter = Some(Arc::new(filter));
        self
    }

    /// Changes the document after it is generated, as `Scramble::afterOpenApiGenerated()` and
    /// `withDocumentTransformers()`.
    #[must_use]
    pub fn with_document_transformers(mut self, transformer: impl Fn(&mut Document) + Send + Sync + 'static) -> Self {
        self.generator.document_transformers.push(Arc::new(transformer));
        self
    }

    /// Changes every operation after it is built, as `withOperationTransformers()`.
    #[must_use]
    pub fn with_operation_transformers(
        mut self,
        transformer: impl Fn(&mut Operation, &ApiRoute) + Send + Sync + 'static,
    ) -> Self {
        self.generator.operation_transformers.push(Arc::new(transformer));
        self
    }

    /// Who may see the documentation outside the `local` environment, as the `viewApiDocs` gate:
    ///
    /// ```ignore
    /// .view_api_docs(|user: User| async move { user.email == "admin@example.com" })
    /// ```
    ///
    /// Guests are refused, as a gate whose user isn't nullable. Without a gate, the documentation
    /// is only open in the `local` environment.
    #[must_use]
    pub fn view_api_docs<U, F, Fut>(mut self, gate: F) -> Self
    where
        U: Authenticatable + Send + 'static,
        F: Fn(U) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.access = DocsAccess::for_user(gate);
        self
    }

    /// Doesn't register `/docs/api` and `/docs/api.json`, as `Scramble::ignoreDefaultRoutes()`.
    /// Register [`docs_ui`](crate::docs_ui) and [`docs_json`](crate::docs_json) yourself.
    #[must_use]
    pub fn ignore_default_routes(mut self) -> Self {
        self.ignores_default_routes = true;
        self
    }
}

impl ServiceProvider for OpenApiServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.instance(self.generator.clone());
        app.instance(self.access.clone());

        if !self.ignores_default_routes {
            app.routing().web(|route| {
                route.get("/docs/api", docs_ui).middleware(restricted_docs_access);
                route
                    .get("/docs/api.json", docs_json)
                    .middleware(restricted_docs_access);
            });
        }

        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
