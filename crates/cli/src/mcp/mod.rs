//! MCP server (`formwork mcp`): lets AI agents convert documents and manage profiles
//! over stdio (SPEC §13).
//!
//! Each tool maps its arguments to one `formwork-ops` call and its result to JSON. Tools
//! read and write only the absolute paths they are given.
//!
//! The protocol runs on one async thread; each tool call holds a thread of a small blocking
//! pool ([`Formwork::call_tool`]), so `ping`, the resources and `notifications/cancelled`
//! are answered while a conversion or a PDF export runs. The work itself runs in a helper
//! process ([`helper`]), which keeps its memory out of the server. Tokio's `sync`, which the
//! pool uses, comes with `rmcp`.

mod bundles;
mod documents;
pub(crate) mod helper;
mod profiles;
mod results;
mod templates;
mod themes;

use std::time::Duration;

use formwork_ops::Cancel;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, Implementation, ListResourcesResult,
    PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult,
    Resource, ResourceContents, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, tool_handler};
use tokio::runtime::Handle;
use tokio::sync::Semaphore;

/// URI of the authoring guide resource.
const GUIDE_URI: &str = "formwork://guide";

/// The authoring guide, served as `formwork://guide`.
const GUIDE: &str = include_str!("guide.md");

/// Sent to the client at initialization.
const INSTRUCTIONS: &str = "Formwork converts Markdown to Word documents that follow company \
templates, and back. Read the resource formwork://guide before writing Markdown for it: it \
lists the supported syntax, the front matter keys and what to avoid. All paths must be absolute.";

/// Tool calls that run at once; a further call waits for one to end, holding no thread.
const MAX_TOOL_JOBS: usize = 2;

/// The tool calls that hold a blocking thread ([`MAX_TOOL_JOBS`]).
static TOOL_JOBS: Semaphore = Semaphore::const_new(MAX_TOOL_JOBS);

/// Blocking threads: one per tool call, and two for Tokio's stdin and stdout, which read and
/// write through the same pool, so that a full pool never stops the server from reading a
/// `ping` or a cancel.
const MAX_BLOCKING_THREADS: usize = MAX_TOOL_JOBS + 2;

/// How long an idle blocking thread lives, with the heap arenas it used.
const BLOCKING_KEEP_ALIVE: Duration = Duration::from_secs(5);

/// Runs the MCP server on stdin and stdout until the client disconnects. A tool call still
/// running then, even a cancelled one, ends before the process exits.
pub(crate) fn serve() -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(MAX_BLOCKING_THREADS)
        .thread_keep_alive(BLOCKING_KEEP_ALIVE)
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let service = Formwork
            .serve(rmcp::transport::stdio())
            .await
            .map_err(std::io::Error::other)?;
        service
            .waiting()
            .await
            .map(drop)
            .map_err(std::io::Error::other)
    })
}

/// Calls a tool in this process. It reads the call's `cancel` through `Extension<Cancel>`.
fn call_tool(
    runtime: &Handle,
    server: &Formwork,
    request: CallToolRequestParams,
    mut context: RequestContext<RoleServer>,
    cancel: Cancel,
) -> Result<CallToolResponse, ErrorData> {
    context.extensions.insert(cancel);
    let call = ToolCallContext::new(server, request, context);
    // The tools are plain functions: the router's future ends at its first poll.
    runtime.block_on(Formwork::tool_router().call(call))
}

/// The server: one tool per operation.
#[derive(Clone)]
pub(crate) struct Formwork;

impl Formwork {
    /// Every tool, from the router of each module.
    fn tool_router() -> ToolRouter<Self> {
        Self::documents_tools()
            + Self::profiles_tools()
            + Self::bundles_tools()
            + Self::templates_tools()
            + Self::themes_tools()
    }
}

#[tool_handler]
impl ServerHandler for Formwork {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new("formwork", env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS)
    }

    /// Runs the tool, at most [`MAX_TOOL_JOBS`] at once, on a thread of the blocking pool, so
    /// that the protocol thread stays free: in a helper process ([`helper::call`]), else in
    /// this one, whose memory is then trimmed ([`formwork_ops::memory`]). A
    /// `notifications/cancelled` cancels the call and ends it at once, with an error that MCP
    /// lets the server drop; the work under way still ends on its own, so that what it writes
    /// follows the conversion's own cancellation rules: a PDF export stops its engine at once
    /// (§11).
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let cancel = Cancel::default();
        let job_cancel = cancel.clone();
        let cancelled = context.ct.clone();
        let server = self.clone();
        let runtime = Handle::current();
        let job = async move {
            let permit = TOOL_JOBS.acquire().await.expect("never closed");
            let work = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                helper::call(&request, &job_cancel).unwrap_or_else(|| {
                    let _job = formwork_ops::memory::track_job(true);
                    call_tool(&runtime, &server, request, context, job_cancel)
                })
            });
            match work.await {
                Ok(response) => response,
                Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
                // Only a runtime that shuts down drops a blocking task before it runs.
                Err(error) => Err(ErrorData::internal_error(error.to_string(), None)),
            }
        };
        match cancelled.run_until_cancelled(job).await {
            Some(response) => response,
            None => {
                cancel.cancel();
                Err(ErrorData::internal_error(
                    "the tool call was cancelled",
                    None,
                ))
            }
        }
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let guide = Resource::new(GUIDE_URI, "guide")
            .with_title("Writing Markdown for Formwork")
            .with_description("Supported syntax, markers, front matter keys and what to avoid")
            .with_mime_type("text/markdown");
        Ok(ListResourcesResult::with_all_items(vec![guide]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if request.uri != GUIDE_URI {
            return Err(ErrorData::resource_not_found(
                format!("unknown resource {}", request.uri),
                None,
            ));
        }
        let contents = ResourceContents::text(GUIDE, GUIDE_URI).with_mime_type("text/markdown");
        Ok(ReadResourceResult::new(vec![contents]).into())
    }
}
