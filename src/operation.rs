//! Operations: what a handler declares about itself, and the operation the generator builds.

use indexmap::IndexMap;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde_json::{Map, Value, json};

use crate::document::Server;

pub(crate) type SchemaFn = fn(&mut SchemaGenerator) -> Schema;

fn reference<T: JsonSchema>(generator: &mut SchemaGenerator) -> Schema {
    generator.subschema_for::<T>()
}

fn inline<T: JsonSchema>(generator: &mut SchemaGenerator) -> Schema {
    T::json_schema(generator)
}

#[derive(Clone)]
pub(crate) struct DeclaredResponse {
    pub(crate) status: String,
    pub(crate) description: String,
    pub(crate) schema: Option<SchemaFn>,
}

/// What a handler declares about its operation: the parts Scramble infers from PHP code, which
/// Rust can't read at run time.
///
/// Types are described with [`schemars::JsonSchema`]; derive it next to `Deserialize` and
/// `Serialize`. Doc comments on the types and their fields become schema descriptions.
///
/// ```ignore
/// OpenApiServiceProvider::new().operation(users::store, |operation| {
///     operation
///         .summary("Create a user")
///         .body::<StoreUser>()
///         .response::<User>(201)
/// })
/// ```
#[derive(Clone, Default)]
pub struct OperationDocs {
    pub(crate) operation_id: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) tags: Option<Vec<String>>,
    pub(crate) deprecated: bool,
    pub(crate) unauthenticated: bool,
    pub(crate) method: Option<String>,
    pub(crate) path: Option<SchemaFn>,
    pub(crate) query: Option<SchemaFn>,
    pub(crate) body: Option<(String, SchemaFn, SchemaFn)>,
    pub(crate) responses: Vec<DeclaredResponse>,
    pub(crate) excluded: bool,
}

impl OperationDocs {
    /// The operation's `operationId`, as `#[Endpoint(operationId: ...)]` or `@operationId`.
    #[must_use]
    pub fn operation_id(mut self, id: impl Into<String>) -> Self {
        self.operation_id = Some(id.into());
        self
    }

    /// The operation's title (`summary`), as the first line of the PHPDoc or `#[Endpoint(title:)]`.
    #[must_use]
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// The operation's `description`, as the rest of the PHPDoc.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Replaces the default tag (the handler's module), as `#[Group('Name')]`.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.get_or_insert_with(Vec::new).push(tag.into());
        self
    }

    /// Marks the operation deprecated, as `@deprecated`.
    #[must_use]
    pub fn deprecated(mut self) -> Self {
        self.deprecated = true;
        self
    }

    /// Marks the operation public (`security: []`), as `@unauthenticated`.
    #[must_use]
    pub fn unauthenticated(mut self) -> Self {
        self.unauthenticated = true;
        self
    }

    /// The method to document when the route answers several, as `#[Endpoint(method:)]`.
    #[must_use]
    pub fn method(mut self, method: impl Into<String>) -> Self {
        self.method = Some(method.into().to_ascii_lowercase());
        self
    }

    /// Leaves the route out of the document, as `#[ExcludeRouteFromDocs]`.
    #[must_use]
    pub fn exclude(mut self) -> Self {
        self.excluded = true;
        self
    }

    /// Describes the path parameters with the fields of `T`, usually the struct of the handler's
    /// `Params<T>`. Parameters `T` doesn't name stay `string`s.
    #[must_use]
    pub fn path<T: JsonSchema>(mut self) -> Self {
        self.path = Some(inline::<T>);
        self
    }

    /// Describes the query parameters with the fields of `T`, usually the struct of the handler's
    /// `Query<T>`.
    #[must_use]
    pub fn query<T: JsonSchema>(mut self) -> Self {
        self.query = Some(inline::<T>);
        self
    }

    /// Describes a JSON request body with `T`, usually the struct of the handler's `Valid<T>` or
    /// `Json<T>`.
    #[must_use]
    pub fn body<T: JsonSchema>(self) -> Self {
        self.body_as::<T>("application/json")
    }

    /// Describes a request body of another media type, such as `multipart/form-data`.
    #[must_use]
    pub fn body_as<T: JsonSchema>(mut self, media_type: impl Into<String>) -> Self {
        self.body = Some((media_type.into(), reference::<T>, inline::<T>));
        self
    }

    /// Describes a JSON response with `T`, for a status such as `200` or `201`.
    #[must_use]
    pub fn response<T: JsonSchema>(self, status: u16) -> Self {
        self.response_with::<T>(status, "")
    }

    /// Describes a JSON response with `T` and a description.
    #[must_use]
    pub fn response_with<T: JsonSchema>(mut self, status: u16, description: impl Into<String>) -> Self {
        self.responses.push(DeclaredResponse {
            status: status.to_string(),
            description: description.into(),
            schema: Some(reference::<T>),
        });
        self
    }

    /// Describes a response without a body, such as `204`.
    #[must_use]
    pub fn empty_response(mut self, status: u16, description: impl Into<String>) -> Self {
        self.responses.push(DeclaredResponse {
            status: status.to_string(),
            description: description.into(),
            schema: None,
        });
        self
    }
}

/// An operation of the document, which operation transformers may change.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    /// The method, lowercase, such as `get`.
    pub method: String,
    /// The route's URI, without the leading slash, with optional parameters as `{name}`.
    pub path: String,
    /// The `operationId`. When `None`, the generator picks a unique one from the handler's path.
    pub operation_id: Option<String>,
    /// The `summary`.
    pub summary: Option<String>,
    /// The `description`.
    pub description: Option<String>,
    /// Whether the operation is `deprecated`.
    pub deprecated: bool,
    /// The `tags`.
    pub tags: Vec<String>,
    /// The `parameters`, as OpenAPI parameter objects.
    pub parameters: Vec<Value>,
    /// The `requestBody`, as an OpenAPI request body object.
    pub request_body: Option<Value>,
    /// The `responses`, by status.
    pub responses: IndexMap<String, Value>,
    /// The `security`: `None` inherits the document's, `Some(vec![])` marks the operation public.
    pub security: Option<Vec<Value>>,
    /// The operation's own `servers`.
    pub servers: Vec<Server>,
    /// Extension properties, such as `x-internal`.
    pub extensions: Map<String, Value>,
}

impl Operation {
    pub(crate) fn new(method: String, path: String) -> Self {
        Self {
            method,
            path,
            operation_id: None,
            summary: None,
            description: None,
            deprecated: false,
            tags: Vec::new(),
            parameters: Vec::new(),
            request_body: None,
            responses: IndexMap::new(),
            security: None,
            servers: Vec::new(),
            extensions: Map::new(),
        }
    }

    /// The operation as JSON, with the keys in Scramble's order and empty ones left out.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        if let Some(id) = &self.operation_id {
            object.insert("operationId".into(), json!(id));
        }
        if let Some(description) = self.description.as_ref().filter(|text| !text.is_empty()) {
            object.insert("description".into(), json!(description));
        }
        if let Some(summary) = self.summary.as_ref().filter(|text| !text.is_empty()) {
            object.insert("summary".into(), json!(summary));
        }
        if self.deprecated {
            object.insert("deprecated".into(), json!(true));
        }
        if !self.tags.is_empty() {
            object.insert("tags".into(), json!(self.tags));
        }
        if !self.parameters.is_empty() {
            object.insert("parameters".into(), Value::Array(self.parameters.clone()));
        }
        if let Some(body) = &self.request_body {
            object.insert("requestBody".into(), body.clone());
        }
        if !self.responses.is_empty() {
            object.insert("responses".into(), json!(self.responses));
        }
        if let Some(security) = &self.security {
            object.insert("security".into(), Value::Array(security.clone()));
        }
        if !self.servers.is_empty() {
            object.insert("servers".into(), json!(self.servers));
        }
        object.extend(self.extensions.clone());
        Value::Object(object)
    }
}
