//! OpenAPI 3.1 documentation for Laravel Rust APIs: a port of
//! [dedoc/scramble](https://github.com/dedoc/scramble).
//!
//! The document is generated from the application's route table, plus what you declare about
//! each handler with [`OperationDocs`] and [`schemars::JsonSchema`]. It is served at
//! `/docs/api.json`, rendered at `/docs/api`, and exported with `openapi:export`.
//!
//! See the [README](https://github.com/rivervo/laravel-openapi) for the guide.

mod commands;
mod config;
mod document;
mod generator;
mod http;
mod operation;
mod provider;
mod routes;
mod security;

pub use crate::commands::export;
pub use crate::config::{ApiPath, ElementsConfig, OpenApiConfig};
pub use crate::document::{Document, Info, OPENAPI_VERSION, Server};
pub use crate::generator::Generator;
pub use crate::http::{DocsAccess, docs_json, docs_ui, restricted_docs_access};
pub use crate::operation::{Operation, OperationDocs};
pub use crate::provider::OpenApiServiceProvider;
pub use crate::routes::{ApiRoute, remember_routes};
pub use crate::security::{MiddlewareAuthSecurityStrategy, SecurityScheme};
/// The `schemars` version the package describes types with; derive `JsonSchema` from it.
pub use schemars;
