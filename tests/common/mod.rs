#![allow(dead_code)]

use laravel::auth::Authenticate;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_openapi::{OpenApiServiceProvider, remember_routes};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub mod handlers {
    pub mod users {
        use laravel::prelude::*;

        pub async fn index() -> &'static str {
            "users"
        }

        pub async fn show(Params(_user): Params<u64>) -> &'static str {
            "user"
        }

        pub async fn store() -> &'static str {
            "stored"
        }

        pub async fn destroy(Params(_user): Params<u64>) -> &'static str {
            "deleted"
        }
    }

    pub mod posts {
        pub async fn index() -> &'static str {
            "posts"
        }
    }

    pub mod internal {
        pub async fn stats() -> &'static str {
            "stats"
        }
    }

    pub async fn home() -> &'static str {
        "home"
    }
}

/// A user of the API.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct User {
    pub id: u64,
    /// The user's email address.
    pub email: String,
}

/// The input of `POST /api/users`.
#[derive(Deserialize, JsonSchema)]
pub struct StoreUser {
    pub email: String,
    pub name: Option<String>,
}

/// The query of `GET /api/users`.
#[derive(Deserialize, JsonSchema)]
pub struct UserFilters {
    /// Only users whose email contains this text.
    pub search: Option<String>,
    pub page: u32,
}

#[derive(Deserialize, JsonSchema)]
pub struct UserParams {
    /// The user's ID.
    pub user: u64,
}

pub fn provider() -> OpenApiServiceProvider {
    OpenApiServiceProvider::new()
        .operation(handlers::users::index, |operation| {
            operation
                .summary("List users")
                .query::<UserFilters>()
                .response::<Vec<User>>(200)
        })
        .operation(handlers::users::store, |operation| {
            operation
                .summary("Create a user")
                .description("Creates a user from an email address.")
                .body::<StoreUser>()
                .response_with::<User>(201, "The new user")
        })
        .operation(handlers::users::show, |operation| {
            operation.path::<UserParams>().response::<User>(200)
        })
        .operation(handlers::users::destroy, |operation| {
            operation.empty_response(204, "Deleted").deprecated()
        })
}

pub fn configure() -> ApplicationBuilder {
    configure_with(provider())
}

pub fn configure_with(provider: OpenApiServiceProvider) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_NAME", "Acme"), ("APP_URL", "https://acme.test")])
        .with_providers(|providers| {
            providers.add(provider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/users", handlers::users::index);
                route.post("/users", handlers::users::store);
                route.get("/users/{user}", handlers::users::show);
                route
                    .delete("/users/{user}", handlers::users::destroy)
                    .middleware(Authenticate);
                route.get("/posts/{post?}", handlers::posts::index);
                route.get("/internal/stats", handlers::internal::stats);
            });
            routing.web(|route| {
                route.get("/", handlers::home);
            });
        })
}

pub fn create() -> Application {
    let app = configure().create();
    remember_routes(&app);
    app
}

/// Generates the document of `app` as `openapi:export --stdout` prints it.
pub async fn export(app: &Application) -> serde_json::Value {
    let output = app.command("openapi:export --stdout").await;
    output.assert_successful();
    serde_json::from_str(output.output()).expect("the document is JSON")
}
