//! The `openapi:export` command, Scramble's `scramble:export`.

use laravel::Application;
use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::container::Inject;

use crate::config::OpenApiConfig;
use crate::generator::Generator;
use crate::routes::ApiRoute;

/// Export the OpenAPI document as JSON.
#[command("openapi:export", visible_alias = "scramble:export")]
pub async fn export(
    app: &Application,
    console: &mut Console,
    generator: Inject<Generator>,
    config: Section<OpenApiConfig>,
    /// The path to save the exported JSON file
    #[arg(long)]
    path: Option<String>,
    /// Write the OpenAPI document to stdout
    #[arg(long)]
    stdout: bool,
    /// The API to export a documentation for
    #[arg(long, default_value = "default")]
    api: String,
) -> laravel::Result<u8> {
    if stdout && path.is_some() {
        console.error("The --stdout and --path options cannot be used together.");
        return Ok(2);
    }

    if api != "default" {
        // Scramble's message; laravel-openapi 0.1 has only the default API (no `registerApi` yet).
        console.error(format!("{api} API is not registered."));
        return Ok(1);
    }

    let routes: Vec<ApiRoute> = app.routes().iter().map(ApiRoute::from).collect();
    let document = generator.generate(&config, &routes).to_json();
    let specification = serde_json::to_string_pretty(&document)?;

    if stdout {
        console.line(specification);
        return Ok(0);
    }

    let filename = path.unwrap_or_else(|| config.export_path.clone());
    std::fs::write(&filename, specification)
        .map_err(|error| laravel::abort_with(500, format!("failed to write `{filename}`: {error}")))?;
    console.info(format!("OpenAPI document exported to {filename}."));

    Ok(0)
}
