//! What every tool shares: the `rmcp` items a tool is written with, path arguments, results
//! and error texts.

pub(super) use rmcp::handler::server::wrapper::Parameters;
pub(super) use rmcp::model::CallToolResult;
pub(super) use rmcp::{tool, tool_router};

use std::path::{Path, PathBuf};

use formwork_ops::{Error, Output};
use serde::Serialize;
use serde_json::Value;

/// A path argument, which must be absolute: the server's working folder is not the agent's.
pub(super) fn absolute(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Err(format!(
            "{}: the path is relative; give an absolute path",
            path.display()
        ))
    }
}

/// The tool error text for an ops error. A file or profile that exists gets a hint.
pub(super) fn message(error: Error) -> String {
    hinted(error, true)
}

/// [`message`] for a tool that writes a file but has no `on_existing`: its hint names
/// only `force`.
pub(super) fn message_without_on_existing(error: Error) -> String {
    hinted(error, false)
}

/// The tool error text for an ops error, with a hint for a file or profile that exists;
/// the hint names `on_existing` only when the tool has it.
fn hinted(error: Error, on_existing: bool) -> String {
    let mut message = error.to_string();
    match error {
        Error::OutputExists(_) if on_existing => {
            message.push_str(" (set force to overwrite, or on_existing to keep_both)");
        }
        Error::OutputExists(_) => message.push_str(" (set force to overwrite)"),
        Error::ProfileExists(_) => message.push_str(" (set force to replace it)"),
        _ => {}
    }
    message
}

/// A result without warnings.
pub(super) fn plain<T>(value: T) -> Output<T> {
    Output {
        value,
        warnings: Vec::new(),
    }
}

/// The tool result, as JSON text and structured content: the warnings and the value, which
/// is the object's fields, or the `key` field when a key is given.
pub(super) fn reply<T: Serialize>(key: Option<&str>, output: Output<T>) -> CallToolResult {
    let value = serde_json::to_value(output.value).expect("results serialize to JSON");
    let mut result = match (key, value) {
        (Some(key), value) => serde_json::Map::from_iter([(key.to_string(), value)]),
        (None, Value::Object(fields)) => fields,
        (None, _) => serde_json::Map::new(),
    };
    result.insert(
        "warnings".into(),
        serde_json::to_value(output.warnings).expect("warnings serialize to JSON"),
    );
    CallToolResult::structured(Value::Object(result))
}
