//! The generator: from the route table and the declared operations to an OpenAPI document.

use std::collections::HashMap;
use std::sync::Arc;

use schemars::SchemaGenerator;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value, json};

use crate::config::OpenApiConfig;
use crate::document::{Document, Info, Server};
use crate::operation::{Operation, OperationDocs, SchemaFn};
use crate::routes::ApiRoute;

pub(crate) type RouteFilter = Arc<dyn Fn(&ApiRoute) -> bool + Send + Sync>;
pub(crate) type DocumentTransformer = Arc<dyn Fn(&mut Document) + Send + Sync>;
pub(crate) type OperationTransformer = Arc<dyn Fn(&mut Operation, &ApiRoute) + Send + Sync>;

/// Path segments that say nothing about an operation, left out of default operation IDs and
/// tags: Scramble's list, plus `handlers`, the Rust counterpart of `controllers`.
const NOISE: [&str; 6] = ["app", "http", "api", "controllers", "invoke", "handlers"];

/// Generates the OpenAPI document. The provider registers it as a service, so a handler or
/// command can generate the document with `Inject<Generator>`.
#[derive(Clone, Default)]
pub struct Generator {
    pub(crate) operations: HashMap<String, OperationDocs>,
    pub(crate) route_filter: Option<RouteFilter>,
    pub(crate) document_transformers: Vec<DocumentTransformer>,
    pub(crate) operation_transformers: Vec<OperationTransformer>,
}

struct Built {
    operation: Operation,
    index: usize,
    names: Option<UniqueName>,
}

/// The handler of the fallback Laravel Rust (0.3 and later) registers under the API prefix, which
/// answers unknown API URIs with a JSON `404`. Laravel has no such route, so Scramble never lists
/// it; a fallback the application declares itself replaces it and is documented as before.
const FRAMEWORK_API_FALLBACK: &str = "laravel::routing::table::not_found";

impl Generator {
    /// The routes the document describes: not the package's own, matching the route filter
    /// (`api_path` and `api_domain` by default), and not excluded by their declaration.
    #[must_use]
    pub fn documented_routes(&self, config: &OpenApiConfig, routes: &[ApiRoute]) -> Vec<ApiRoute> {
        routes
            .iter()
            .filter(|route| !route.handler.starts_with("laravel_openapi::"))
            .filter(|route| route.handler != FRAMEWORK_API_FALLBACK)
            .filter(|route| match &self.route_filter {
                Some(filter) => filter(route),
                None => {
                    config.api_path.matches(&route.uri)
                        && config
                            .api_domain
                            .as_ref()
                            .is_none_or(|domain| route.domain.as_ref() == Some(domain))
                }
            })
            .filter(|route| !self.operations.get(&route.handler).is_some_and(|docs| docs.excluded))
            .cloned()
            .collect()
    }

    /// Generates the document for `routes`, such as `app.routes()` converted with
    /// [`ApiRoute::from`]. Call it inside the application (a request, a command or
    /// `Application::scope`), because server URLs are made with `laravel::url::to`.
    #[must_use]
    pub fn generate(&self, config: &OpenApiConfig, routes: &[ApiRoute]) -> Document {
        let routes = self.documented_routes(config, routes);

        let strategy = config
            .security_strategy
            .as_ref()
            .filter(|strategy| routes.iter().any(|route| strategy.route_has_middleware(route)));

        let mut document = make_document(config);
        let mut schemas = SchemaGenerator::new(SchemaSettings::draft2020_12().with(|settings| {
            settings.definitions_path = "/components/schemas".into();
            settings.meta_schema = None;
        }));

        let mut built: Vec<Built> = routes
            .iter()
            .enumerate()
            .map(|(index, route)| {
                let docs = self.operations.get(&route.handler);
                let mut operation = build_operation(route, docs, &mut schemas);

                if let Some(strategy) = strategy
                    && !strategy.route_has_middleware(route)
                {
                    operation.security = Some(Vec::new());
                }
                for transformer in &self.operation_transformers {
                    transformer(&mut operation, route);
                }

                let explicit = docs.and_then(|docs| docs.operation_id.clone());
                let names = (explicit.is_some() || !route.is_closure()).then(|| UniqueName {
                    eloquent: explicit,
                    unique: unique_parts(&route.handler),
                });

                Built {
                    operation,
                    index,
                    names,
                }
            })
            .collect();

        built.sort_by(|a, b| {
            a.operation
                .tags
                .first()
                .cmp(&b.operation.tags.first())
                .then(a.index.cmp(&b.index))
        });

        set_unique_operation_ids(&mut built);

        for Built { operation, .. } in built {
            let path = format!("/{}", config.api_path.strip_prefix(&operation.path));
            document
                .paths
                .entry(path)
                .or_default()
                .insert(operation.method.clone(), operation);
        }

        document.schemas = schemas.take_definitions(true);

        for transformer in &self.document_transformers {
            transformer(&mut document);
        }
        if let Some(strategy) = strategy {
            document.secure(strategy.scheme.clone());
        }

        document
    }
}

fn make_document(config: &OpenApiConfig) -> Document {
    let app_name = laravel::config().app.name.clone();
    let title = config
        .ui_title
        .clone()
        .filter(|title| !title.is_empty())
        .unwrap_or(app_name);

    let mut document = Document::new(Info {
        title,
        version: config.info_version.clone(),
        description: config.info_description.clone(),
    });

    let servers = config.servers.clone().unwrap_or_else(|| {
        let server_path = config.api_path.server_path();
        let url = match &config.api_domain {
            Some(domain) => {
                let root = laravel::url::to("/");
                let protocol = root.split("://").next().unwrap_or("http");
                format!("{protocol}://{domain}/{server_path}")
            }
            None => server_path.to_owned(),
        };
        vec![(String::new(), url)]
    });

    for (description, url) in servers {
        let url = laravel::url::to(if url.is_empty() { "/" } else { &url });
        document.servers.push(Server { url, description });
    }

    document
}

fn build_operation(route: &ApiRoute, docs: Option<&OperationDocs>, schemas: &mut SchemaGenerator) -> Operation {
    let method = docs
        .and_then(|docs| docs.method.clone())
        .filter(|method| {
            route
                .methods
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(method) || candidate == "ANY")
        })
        .unwrap_or_else(|| route.method());

    let path = route.uri.trim_matches('/').replace("?}", "}").replace("{*", "{");

    let mut operation = Operation::new(method, path);
    operation.tags = docs
        .and_then(|docs| docs.tags.clone())
        .unwrap_or_else(|| default_tags(&route.handler));

    operation.parameters = path_parameters(&operation.path, docs.and_then(|docs| docs.path), schemas);

    let Some(docs) = docs else {
        return operation;
    };

    operation.summary.clone_from(&docs.summary);
    operation.description.clone_from(&docs.description);
    operation.deprecated = docs.deprecated;
    if docs.unauthenticated {
        operation.security = Some(Vec::new());
    }

    if let Some(query) = docs.query {
        operation
            .parameters
            .extend(object_parameters(query, schemas, "query", |_| false));
    }

    if let Some((media_type, reference, inline)) = &docs.body {
        let required = inline(schemas)
            .get("required")
            .and_then(Value::as_array)
            .is_some_and(|required| !required.is_empty());
        let mut body = Map::new();
        if required {
            body.insert("required".into(), json!(true));
        }
        body.insert(
            "content".into(),
            json!({ media_type.clone(): { "schema": reference(schemas).to_value() } }),
        );
        operation.request_body = Some(Value::Object(body));
    }

    for response in &docs.responses {
        let mut object = Map::new();
        object.insert("description".into(), json!(response.description));
        if let Some(schema) = response.schema {
            object.insert(
                "content".into(),
                json!({ "application/json": { "schema": schema(schemas).to_value() } }),
            );
        }
        operation
            .responses
            .insert(response.status.clone(), Value::Object(object));
    }

    operation
}

/// Every `{name}` of the path, as a required `string`, unless `declared` describes it.
fn path_parameters(path: &str, declared: Option<SchemaFn>, schemas: &mut SchemaGenerator) -> Vec<Value> {
    let declared: Vec<Value> = declared
        .map(|declared| object_parameters(declared, schemas, "path", |_| true))
        .unwrap_or_default();

    path.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(name, _)| name))
        .map(|name| {
            declared
                .iter()
                .find(|parameter| parameter["name"] == name)
                .cloned()
                .unwrap_or_else(
                    || json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } }),
                )
        })
        .collect()
}

/// One parameter per property of an object schema, as Scramble documents validation rules.
fn object_parameters(
    schema: SchemaFn,
    schemas: &mut SchemaGenerator,
    location: &str,
    always_required: fn(&str) -> bool,
) -> Vec<Value> {
    let schema = schema(schemas).to_value();
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };

    properties
        .iter()
        .map(|(name, property)| {
            let mut property = property.clone();
            let description = property
                .as_object_mut()
                .and_then(|property| property.remove("description"));

            let mut parameter = Map::new();
            parameter.insert("name".into(), json!(name));
            parameter.insert("in".into(), json!(location));
            if always_required(name) || required.contains(&name.as_str()) {
                parameter.insert("required".into(), json!(true));
            }
            if let Some(description) = description {
                parameter.insert("description".into(), description);
            }
            parameter.insert("schema".into(), property);
            Value::Object(parameter)
        })
        .collect()
}

/// The handler's module, as Scramble tags an operation with its controller's name: `users` for
/// `app::http::handlers::users::store` becomes `Users`.
fn default_tags(handler: &str) -> Vec<String> {
    if handler.contains("{{closure}}") {
        return Vec::new();
    }

    let parts: Vec<&str> = handler.split("::").collect();
    let Some(module) = parts.len().checked_sub(2).map(|index| parts[index]) else {
        return Vec::new();
    };
    if NOISE.contains(&module.to_ascii_lowercase().as_str()) {
        return Vec::new();
    }

    vec![studly(module)]
}

fn studly(name: &str) -> String {
    name.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

fn camel(name: &str) -> String {
    if name == name.to_ascii_uppercase() {
        return name.to_ascii_lowercase();
    }

    let studly = studly(name);
    let mut chars = studly.chars();
    chars
        .next()
        .map(|first| first.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

fn unique_parts(handler: &str) -> Vec<String> {
    handler
        .split("::")
        .filter(|part| !part.is_empty() && !part.contains('{'))
        .map(camel)
        .filter(|part| !NOISE.contains(&part.to_ascii_lowercase().as_str()))
        .collect()
}

/// Scramble's `UniqueNameOptions`: an explicit name, and the parts of the handler's path.
struct UniqueName {
    eloquent: Option<String>,
    unique: Vec<String>,
}

impl UniqueName {
    fn fallback_eloquent(&self) -> String {
        let skip = self.unique.len().saturating_sub(2);
        self.unique[skip..].join(".")
    }

    fn fallback(&self) -> String {
        self.unique.join(".")
    }
}

/// Scramble's `setUniqueOperationId`: the explicit ID when it is unique, then the last two parts
/// of the handler's path, then all of them, then all of them with the operation's position.
fn set_unique_operation_ids(built: &mut [Built]) {
    let mut eloquent: HashMap<String, usize> = HashMap::new();
    let mut fallback_eloquent: HashMap<String, usize> = HashMap::new();
    let mut fallback: HashMap<String, usize> = HashMap::new();

    for item in built.iter().filter(|item| item.operation.operation_id.is_none()) {
        if let Some(name) = &item.names {
            *eloquent.entry(name.eloquent.clone().unwrap_or_default()).or_default() += 1;
            *fallback_eloquent.entry(name.fallback_eloquent()).or_default() += 1;
            *fallback.entry(name.fallback()).or_default() += 1;
        }
    }

    for (index, item) in built.iter_mut().enumerate() {
        if item.operation.operation_id.is_some() {
            continue;
        }
        let Some(name) = &item.names else {
            continue;
        };

        let id = match &name.eloquent {
            Some(explicit) if eloquent.get(explicit) == Some(&1) => explicit.clone(),
            _ if fallback_eloquent.get(&name.fallback_eloquent()) == Some(&1) => name.fallback_eloquent(),
            _ if fallback.get(&name.fallback()) == Some(&1) => name.fallback(),
            _ => format!("{}_{index}", name.fallback()),
        };
        item.operation.operation_id = Some(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_tags_come_from_the_handler_module() {
        assert_eq!(default_tags("app::http::handlers::users::store"), ["Users"]);
        assert_eq!(default_tags("app::http::handlers::api_tokens::store"), ["ApiTokens"]);
        assert!(default_tags("app::http::handlers::home").is_empty());
        assert!(default_tags("app::routes::api::{{closure}}").is_empty());
    }

    #[test]
    fn unique_parts_leave_out_noise() {
        assert_eq!(unique_parts("app::http::handlers::users::store"), ["users", "store"]);
        assert_eq!(
            unique_parts("app::http::handlers::v1::user_posts::list_all"),
            ["v1", "userPosts", "listAll"]
        );
    }
}
