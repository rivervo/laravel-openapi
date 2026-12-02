//! The OpenAPI document that document transformers receive.

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::operation::Operation;
use crate::security::SecurityScheme;

/// The OpenAPI version the document declares, as Scramble's `serializeAs31`.
pub const OPENAPI_VERSION: &str = "3.1.2";

/// The `info` object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    /// The API's title: `ui.title`, or `APP_NAME`.
    pub title: String,
    /// The API's version: `info.version`.
    pub version: String,
    /// The description: `info.description`.
    pub description: String,
}

/// A `servers` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Server {
    /// The server's URL.
    pub url: String,
    /// The server's description.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// The generated OpenAPI 3.1 document, as Scramble's `OpenApi` object.
///
/// Document transformers receive it before it is serialized:
///
/// ```ignore
/// OpenApiServiceProvider::new().with_document_transformers(|document| {
///     document.secure(SecurityScheme::http("bearer"));
/// })
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// The `info` object.
    pub info: Info,
    /// The `servers`.
    pub servers: Vec<Server>,
    /// The `tags`, as OpenAPI tag objects.
    pub tags: Vec<Value>,
    /// The document-wide `security` requirements.
    pub security: Vec<Value>,
    /// The operations, by path (with its leading slash) and then by method.
    pub paths: IndexMap<String, IndexMap<String, Operation>>,
    /// `components.schemas`.
    pub schemas: Map<String, Value>,
    /// `components.securitySchemes`.
    pub security_schemes: IndexMap<String, SecurityScheme>,
    /// Extension properties of the document, such as `x-tagGroups`.
    pub extensions: Map<String, Value>,
}

impl Document {
    pub(crate) fn new(info: Info) -> Self {
        Self {
            info,
            servers: Vec::new(),
            tags: Vec::new(),
            security: Vec::new(),
            paths: IndexMap::new(),
            schemas: Map::new(),
            security_schemes: IndexMap::new(),
            extensions: Map::new(),
        }
    }

    /// Adds a security scheme and requires it for the whole document, as Scramble's `secure()`.
    pub fn secure(&mut self, scheme: SecurityScheme) -> &mut Self {
        self.security.push(json!({ scheme.scheme_name.clone(): [] }));
        self.security_schemes.insert(scheme.scheme_name.clone(), scheme);
        self
    }

    /// Adds a server.
    pub fn add_server(&mut self, url: impl Into<String>, description: impl Into<String>) -> &mut Self {
        self.servers.push(Server {
            url: url.into(),
            description: description.into(),
        });
        self
    }

    /// Every operation, in document order.
    pub fn operations(&self) -> impl Iterator<Item = &Operation> {
        self.paths.values().flat_map(IndexMap::values)
    }

    /// Every operation, in document order, to change.
    pub fn operations_mut(&mut self) -> impl Iterator<Item = &mut Operation> {
        self.paths.values_mut().flat_map(IndexMap::values_mut)
    }

    /// The document as JSON, with the keys in Scramble's order.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        object.insert("openapi".into(), json!(OPENAPI_VERSION));

        let mut info = Map::new();
        info.insert("title".into(), json!(self.info.title));
        info.insert("version".into(), json!(self.info.version));
        if !self.info.description.is_empty() {
            info.insert("description".into(), json!(self.info.description));
        }
        object.insert("info".into(), Value::Object(info));

        if !self.servers.is_empty() {
            object.insert("servers".into(), json!(self.servers));
        }
        if !self.tags.is_empty() {
            object.insert("tags".into(), Value::Array(self.tags.clone()));
        }
        if !self.security.is_empty() {
            object.insert("security".into(), Value::Array(self.security.clone()));
        }
        if !self.paths.is_empty() {
            let paths: Map<String, Value> = self
                .paths
                .iter()
                .map(|(path, operations)| {
                    let operations: Map<String, Value> = operations
                        .iter()
                        .map(|(method, operation)| (method.clone(), operation.to_json()))
                        .collect();
                    (path.clone(), Value::Object(operations))
                })
                .collect();
            object.insert("paths".into(), Value::Object(paths));
        }

        let mut components = Map::new();
        if !self.security_schemes.is_empty() {
            let schemes: Map<String, Value> = self
                .security_schemes
                .iter()
                .map(|(name, scheme)| (name.clone(), Value::Object(scheme.object.clone())))
                .collect();
            components.insert("securitySchemes".into(), Value::Object(schemes));
        }
        if !self.schemas.is_empty() {
            components.insert("schemas".into(), Value::Object(self.schemas.clone()));
        }
        if !components.is_empty() {
            object.insert("components".into(), Value::Object(components));
        }

        object.extend(self.extensions.clone());
        Value::Object(object)
    }
}
