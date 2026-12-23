//! Tool calls in a helper process ([`formwork_ops::job`]): the memory a document, a
//! template or a profile takes goes with the helper. The server would keep it, since the
//! macOS allocator gives no large block back (SPEC §15).

use std::io::{Write, stderr};
use std::sync::Once;

use formwork_ops::job::{Job, NoHelper, run};
use formwork_ops::{Cancel, Language, Output, formwork_home};
use rmcp::ErrorData;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, JsonObject,
    NumberOrString,
};
use rmcp::service::{RequestContext, serve_directly};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mcp::{Formwork, call_tool};

/// The tools the server runs itself: they read no document, template or whole profile.
const LIGHT_TOOLS: [&str; 3] = ["list_profiles", "list_themes", "profile_folder"];

/// The reply of a tool as the job carries it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireReply {
    Result(CallToolResult),
    Error(ErrorData),
}

/// Calls the tool of `request` in a helper process of this executable, until `cancel` stops
/// it. A helper that crashes is an error of the tool. `None` when the server is to call the
/// tool itself: a light one, or any when no helper can take it, e.g. since an update
/// replaced the executable while the server runs. The first time, stderr says why.
pub(super) fn call(
    request: &CallToolRequestParams,
    cancel: &Cancel,
) -> Option<Result<CallToolResponse, ErrorData>> {
    if LIGHT_TOOLS.contains(&request.name.as_ref()) {
        return None;
    }
    let job = Job::CallTool {
        name: request.name.to_string(),
        arguments: request.arguments.clone().unwrap_or_default(),
    };
    let ran = match crate::diagrams::helper() {
        Some(cli) => run(&cli, &formwork_home(), &job, cancel),
        None => Err(NoHelper("the system does not name the executable".into())),
    };
    match ran {
        Ok(Ok(Output { value, .. })) => Some(match value {
            WireReply::Result(result) => Ok(result.into()),
            WireReply::Error(error) => Err(error),
        }),
        Ok(Err(failure)) => {
            let message = ContentBlock::text(failure.text.render(Language::En));
            Some(Ok(CallToolResult::error(vec![message]).into()))
        }
        Err(NoHelper(reason)) => {
            static SAID: Once = Once::new();
            SAID.call_once(|| {
                // A closed stderr is no reason to fail the call.
                let _ = writeln!(
                    stderr(),
                    "formwork mcp: no helper process, the calls run in the server: {reason}"
                );
            });
            None
        }
    }
}

/// Calls a tool in this process, the helper: the reply that [`call`] reads.
pub(crate) fn serve_call(name: String, arguments: JsonObject, cancel: Cancel) -> Value {
    let reply = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))
        .and_then(|runtime| {
            // A call needs the peer of a session: this one has no client, and no tool asks
            // it anything.
            let _guard = runtime.enter();
            let nobody = (tokio::io::empty(), tokio::io::sink());
            let session = serve_directly(Formwork, nobody, None);
            let context = RequestContext::new(NumberOrString::Number(1), session.peer().clone());
            let request = CallToolRequestParams::new(name).with_arguments(arguments);
            call_tool(runtime.handle(), &Formwork, request, context, cancel)
        });
    let reply = match reply {
        Ok(CallToolResponse::Complete(result)) => WireReply::Result(result),
        Ok(_) => WireReply::Error(ErrorData::internal_error(
            "a tool that runs in a helper answers at once",
            None,
        )),
        Err(error) => WireReply::Error(error),
    };
    serde_json::to_value(reply).expect("a reply serializes to JSON")
}
