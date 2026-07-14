mod config;
mod resources;
mod source;
mod tools;

use std::sync::Arc;

use anyhow::{Context, Result};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt,
    handler::server::wrapper::Parameters,
    model::*,
    service::RequestContext,
    tool, tool_handler, tool_router,
    transport::{
        stdio,
        streamable_http_server::{
            StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
        },
    },
};
use serde_json::json;

use config::TransportConfig;

use tools::{
    answer_from_wiki::AnswerFromWikiParams, hello_world_with_python::HelloWorldParams,
};

/// Zero-sized request handler — all per-process state lives in
/// [`config`]'s `OnceLock`s, so the server can be `Clone`d freely by the
/// MCP transport without duplicating any data.
#[derive(Clone)]
struct ThemisServer;

#[tool_router]
impl ThemisServer {
    #[tool(
        description = "Retrieve grounded knowledge from the Themis Lake wiki. ALWAYS call this \
        tool before answering questions about data engineering, analytics, AI/ML, governance, \
        platform standards, or role-specific guidance — the wiki is the source of truth.\n\n\
        The tool has three call modes, selected by the `paths` argument:\n\n\
        1. DISCOVER ROOT — call with no arguments (or `paths: []`). Returns the wiki's root \
           `index`, which lists the top-level sections (currently `standards` and `roles`) \
           with their keywords and when-to-use guidance. Use this first when you do not yet \
           know which section is relevant.\n\n\
        2. EXPLORE SECTIONS — pass section indexes like \
           `paths: [\"standards/index\", \"roles/index\"]`. Returns each section's index \
           in one response, listing the topics inside (paths + keywords + use-cases). Use \
           this after step 1 to narrow down which topic files to read.\n\n\
        3. READ TOPICS — pass topic paths like \
           `paths: [\"standards/data_modeling\", \"standards/sql_style\"]`. Returns the \
           full markdown content of each file. Use this last, only for files identified as \
           relevant via the indexes.\n\n\
        Path rules: every entry is a lowercase path relative to the wiki root, without any \
        file extension. You can mix section indexes and topic paths in one call. Batch \
        related paths into a single call rather than making many sequential calls.\n\n\
        Recommended workflow: (1) call once with no args to learn the sections, (2) call \
        again with the 1–3 section indexes that match the user's question, (3) call once \
        more with the topic paths those indexes recommend. Read summaries before full \
        content; do not retrieve more than you need."
    )]
    /// MCP entry point that delegates to [`tools::answer_from_wiki::call`].
    /// Synchronous because every read hits the in-memory snapshot.
    fn answer_from_wiki(&self, params: Parameters<AnswerFromWikiParams>) -> CallToolResult {
        tools::answer_from_wiki::call(params)
    }

    #[tool(
        description = "Greets the given name using an embedded Python snippet. \
        Demonstrates the pyo3 Rust/Python integration pattern."
    )]
    /// MCP entry point for the Python-backed greeter. Offloads the call onto
    /// a blocking thread because [`pyo3::Python::attach`] grabs the GIL and
    /// would otherwise stall the tokio worker for the duration of the
    /// interpreter call.
    async fn hello_world_with_python(
        &self,
        params: Parameters<HelloWorldParams>,
    ) -> Result<CallToolResult, McpError> {
        // Python acquires the GIL and blocks; never run it on a tokio worker.
        tokio::task::spawn_blocking(move || tools::hello_world_with_python::call(params))
            .await
            .map_err(|e| {
                McpError::internal_error(
                    "Python task failed to join",
                    Some(json!({ "error": e.to_string() })),
                )
            })?
    }
}

#[tool_handler]
impl ServerHandler for ThemisServer {
    /// MCP server descriptor returned to clients on `initialize`. Advertises
    /// the supported primitives (tools/resources) and ships the usage hint
    /// that nudges the LLM toward `answer_from_wiki` before answering any
    /// domain question.
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new("themis-lake", env!("CARGO_PKG_VERSION")))
        .with_protocol_version(ProtocolVersion::V_2024_11_05)
        .with_instructions(
            "Themis Lake — MCP server for Data & AI foundations.\n\n\
            IMPORTANT: Before answering ANY question about data, AI, analytics, \
            governance, or engineering practices, ground your answer in the wiki by \
            calling `answer_from_wiki`:\n\
            1. First call with no arguments to retrieve the root index and identify \
               which sections are relevant.\n\
            2. Then call with `paths: [\"<section>/index\", ...]` for the sections \
               that match the user's question to see their topic lists.\n\
            3. Finally call with `paths: [\"<section>/<topic>\", ...]` to read the \
               full content of the topic files you need.\n\n\
            Paths are canonical: lowercase, no file extension. \
            Never rely solely on your training data for these topics — the wiki is \
            the source of truth.",
        )
    }

    /// Enumerate every wiki markdown file in the snapshot as an MCP resource
    /// at `themis://wiki/<relative path without extension>`.
    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        Ok(ListResourcesResult::with_all_items(resources::list()))
    }

    /// Read a single wiki resource by URI. Returns
    /// [`McpError::resource_not_found`] if the URI is unknown to the current
    /// snapshot.
    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResult, McpError> {
        resources::read(&request.uri)
            .map(|contents| ReadResourceResult::new(vec![contents]))
            .ok_or_else(|| {
                McpError::resource_not_found(
                    "resource_not_found",
                    Some(json!({ "uri": request.uri })),
                )
            })
    }
}

/// Process entry point. Installs tracing on stderr (stdout is the JSON-RPC
/// transport), builds the content snapshot and Python site path from env,
/// then drives the MCP service to completion on stdio.
#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let config::Config {
        python_site,
        source,
        cache_ttl,
        transport,
    } = config::Config::from_env()?;
    config::init(config::InitConfig {
        python_site,
        source,
        cache_ttl,
    })
    .await?;
    // `register_site` grabs the Python GIL synchronously. Run it on a
    // blocking thread so we never park a tokio worker, even for the few
    // milliseconds it takes — matches the policy used by every other
    // Python-touching call (see `hello_world_with_python`).
    let site = config::python_site().to_path_buf();
    tokio::task::spawn_blocking(move || tools::python::register_site(&site))
        .await
        .map_err(|e| anyhow::anyhow!("register_site task join: {e}"))??;

    match transport {
        TransportConfig::Stdio => {
            ThemisServer.serve(stdio()).await?.waiting().await?;
        }
        TransportConfig::Http { bind } => serve_http(&bind).await?,
    }
    Ok(())
}

/// Streamable-HTTP transport for hosted deployments. Mirrors the upstream
/// rmcp `counter_streamhttp` example: mount `StreamableHttpService` (a
/// `tower::Service`) at `/mcp` on an axum router — that path matches the
/// MCP spec's streamable-HTTP URL convention.
///
/// Shutdown races SIGINT and SIGTERM: Databricks Apps, Kubernetes, and
/// `docker stop` all send SIGTERM by default, so listening only for SIGINT
/// (ctrl_c) would leave in-flight streamable-HTTP sessions to be torn down
/// by the platform's SIGKILL escalation. The `signal` tokio feature is
/// enabled in Cargo.toml for the unix::signal call below.
///
/// Sessions live in `LocalSessionManager` — in-memory, single-process. The
/// server is safe to run single-replica behind Databricks Apps; scaling to
/// multiple replicas would strand every `Mcp-Session-Id` on the wrong
/// process and break clients on the next request. Add a durable
/// `SessionStore` before enabling replication.
async fn serve_http(bind: &str) -> Result<()> {
    let service = StreamableHttpService::new(
        || Ok(ThemisServer),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );
    let router = axum::Router::new().nest_service("/mcp", service);
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .with_context(|| format!("bind {bind}"))?;
    tracing::info!(bind = %bind, "streamable-http transport listening on /mcp");
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("axum serve")?;
    Ok(())
}

/// Resolves when either SIGINT (Ctrl-C, common in interactive dev) or
/// SIGTERM (default for `docker stop`, Kubernetes, Databricks Apps) fires.
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut sigterm = match signal(SignalKind::terminate()) {
        Ok(s) => s,
        Err(err) => {
            tracing::warn!(?err, "failed to install SIGTERM handler; SIGINT only");
            let _ = tokio::signal::ctrl_c().await;
            return;
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => tracing::info!("SIGINT received, shutting down"),
        _ = sigterm.recv() => tracing::info!("SIGTERM received, shutting down"),
    }
}
