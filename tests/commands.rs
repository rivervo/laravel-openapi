//! `openapi:export`, Scramble's `scramble:export`. Ported from `ExportDocumentationTest`.

mod common;

use laravel::testing::prelude::*;
use laravel_openapi::OpenApiConfig;

#[laravel::test(app = common::create)]
async fn exports_to_the_given_path(app: Application) {
    let dir = std::env::temp_dir().join(format!("laravel-openapi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("exported.json");

    app.command_args(["openapi:export", "--path", path.to_str().unwrap()])
        .await
        .assert_successful()
        .assert_error_output_contains(&format!("OpenAPI document exported to {}.", path.display()));

    let document: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(document, common::export(&app).await);
    std::fs::remove_dir_all(dir).unwrap();
}

#[laravel::test]
async fn exports_to_the_configured_export_path() {
    let dir = std::env::temp_dir().join(format!("laravel-openapi-config-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("api.json");
    let configured = path.to_str().unwrap().to_owned();

    let app = common::configure()
        .with_config(move |config, _| {
            config.section_mut::<OpenApiConfig>().export_path = configured;
        })
        .create();
    app.command("openapi:export").await.assert_successful();

    assert!(path.exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[laravel::test(app = common::create)]
async fn scramble_export_is_an_alias(app: Application) {
    let output = app.command("scramble:export --stdout").await;
    output.assert_successful();

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(output.output()).unwrap(),
        common::export(&app).await
    );
}

#[laravel::test(app = common::create)]
async fn stdout_and_path_cannot_be_used_together(app: Application) {
    app.command("openapi:export --stdout --path=api.json")
        .await
        .assert_exit_code(2)
        .assert_error_output_contains("The --stdout and --path options cannot be used together.");
}

#[laravel::test(app = common::create)]
async fn only_the_default_api_exists(app: Application) {
    app.command("openapi:export --stdout --api=v2")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("v2 API is not registered.");
}
