//! Drives `formwork mcp` through an MCP client over stdio, with a temporary `FORMWORK_HOME`.

mod documents;
mod guide;
mod profiles;
mod session;
mod templates;
mod themes;

use crate::common;

use common::Home;
use rmcp::model::{CallToolRequestParams, ClientConfig};
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};

const SPEC: &str = "---\ntitle: Spec\nversion: \"1.09\"\nauthor: Ann\nprofile: corp\n---\n\nBody\n";

type Client = RunningService<RoleClient, ClientConfig>;

/// Starts `formwork mcp` on the home and connects a client.
async fn connect(home: &Home) -> Client {
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_formwork"));
    command
        .arg("mcp")
        .env("FORMWORK_HOME", home.root())
        .current_dir(home.work());
    let transport = TokioChildProcess::new(command).expect("start formwork mcp");
    ClientConfig::default()
        .serve(transport)
        .await
        .expect("initialize")
}

/// What a tool call gave back.
struct Reply {
    is_error: bool,
    /// Structured content on success, the error text on failure.
    value: Value,
}

async fn call(client: &Client, tool: &str, arguments: Value) -> Reply {
    let Value::Object(arguments) = arguments else {
        panic!("arguments must be an object");
    };
    let result = client
        .call_tool(CallToolRequestParams::new(tool.to_string()).with_arguments(arguments))
        .await
        .expect("tool call");
    let is_error = result.is_error == Some(true);
    let value = if is_error {
        let text = result.content[0].as_text().expect("text content");
        Value::String(text.text.clone())
    } else {
        result.structured_content.expect("structured content")
    };
    Reply { is_error, value }
}

/// A successful reply.
async fn ok(client: &Client, tool: &str, arguments: Value) -> Value {
    let reply = call(client, tool, arguments).await;
    assert!(!reply.is_error, "{tool}: {}", reply.value);
    reply.value
}

/// The error text of a failed call.
async fn error(client: &Client, tool: &str, arguments: Value) -> String {
    let reply = call(client, tool, arguments).await;
    assert!(reply.is_error, "{tool} should fail: {}", reply.value);
    reply.value.as_str().expect("error text").to_string()
}

fn path(path: &std::path::Path) -> String {
    path.to_str().expect("UTF-8 path").to_string()
}

#[tokio::test]
async fn lists_the_tools_with_schemas() {
    let home = Home::new();
    let client = connect(&home).await;
    let tools = client.list_all_tools().await.expect("tools");
    let mut names: Vec<_> = tools.iter().map(|tool| tool.name.to_string()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "accept_template",
            "add_variant",
            "bake_template",
            "bump_version",
            "check_markdown",
            "check_template",
            "convert_docx",
            "convert_markdown",
            "copy_template",
            "document_info",
            "document_starter",
            "edit_template_texts",
            "export_profiles",
            "export_template",
            "export_theme",
            "get_profile",
            "import_profiles",
            "inspect_template",
            "list_profiles",
            "list_themes",
            "mark_template",
            "profile_folder",
            "remove_all_profiles",
            "remove_profile",
            "remove_variant",
            "render_profile_preview",
            "replace_template",
            "restore_template",
            "save_profile",
            "set_default_language",
            "set_profile",
            "template_places",
            "template_styles",
            "template_texts",
            "theme_words"
        ]
    );
    for tool in &tools {
        assert!(
            tool.description.is_some(),
            "{} has no description",
            tool.name
        );
    }
    let convert = tools.iter().find(|t| t.name == "convert_markdown").unwrap();
    let schema = Value::Object(convert.input_schema.as_ref().clone());
    assert_eq!(schema["required"], json!(["path"]));
    assert!(schema["properties"]["values"]["description"].is_string());
}

#[tokio::test]
async fn the_server_names_itself_formwork() {
    let home = Home::new();
    let client = connect(&home).await;
    let info = client
        .peer_info()
        .and_then(|info| info.server_info.clone())
        .expect("server info");
    assert_eq!(info.name, "formwork");
    assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn tool_errors_name_the_problem() {
    let home = Home::new();
    let client = connect(&home).await;

    let relative = error(&client, "convert_markdown", json!({ "path": "spec.md" })).await;
    assert!(
        relative.contains("spec.md") && relative.contains("absolute"),
        "{relative}"
    );
    let relative_output = error(
        &client,
        "convert_markdown",
        json!({ "path": path(&home.write("a.md", SPEC)), "output": "out.docx" }),
    )
    .await;
    assert!(relative_output.contains("absolute"), "{relative_output}");

    let missing = home.work().join("missing.md");
    let message = error(
        &client,
        "convert_markdown",
        json!({ "path": path(&missing) }),
    )
    .await;
    assert!(message.contains("missing.md"), "{message}");
    let message = error(&client, "check_markdown", json!({ "path": "rel.md" })).await;
    assert!(message.contains("absolute"), "{message}");
}
