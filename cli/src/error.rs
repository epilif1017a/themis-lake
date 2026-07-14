//! Structured error variants for themis. Programmatic callers (tests, future
//! UI surfaces) can pattern-match on these instead of string-grepping
//! [`anyhow`] messages.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ThemisError {
    #[error("source path does not exist: {0}")]
    SourceNotFound(PathBuf),

    #[error("source path is not a directory: {0}")]
    SourceNotDirectory(String),

    #[error("unsafe path detected: {0}")]
    UnsafePath(String),

    #[error("databricks CLI not found on PATH")]
    DatabricksCLIMissing,

    #[error("databricks CLI check failed")]
    DatabricksCLICheckFailed,

    #[error("git clone failed for {url}: exit code {code}")]
    GitCloneFailed { url: String, code: i32 },

    #[error("'databricks aitools install' failed: exit code {code}")]
    AitoolsInstallFailed { code: i32 },

    #[error("'databricks aitools install' produced no output at {0}")]
    AitoolsNoOutput(PathBuf),

    #[error("CLAUDE.md exists and --force not specified")]
    ClaudeMdExists,

    #[error("AGENTS.md exists and --force not specified")]
    AgentsMdExists,

    #[error(
        ".assistant_workspace_instructions.md already exists in the Databricks \
         workspace — pass --force to overwrite it"
    )]
    WorkspaceInstructionsExists,

    #[error(
        "geniecode accepts at most one instructions file per install \
         (Genie Code has a single workspace-instructions file), but {count} \
         matched: {names}. Narrow the batch with --include <NAME>."
    )]
    GeniecodeInstructionsAmbiguous { count: usize, names: String },

    #[error("geniecode target does not accept {0} — only skills and instructions")]
    GeniecodeKindUnsupported(&'static str),

    #[error("{0} installation(s) failed")]
    InstallationsFailed(usize),

    #[error("MCP manifest for '{0}' declares no transport (need [transport.stdio] or [transport.http])")]
    McpManifestMissingTransport(String),

    #[error("MCP manifest at {0} is missing a non-empty `name` field")]
    McpManifestMissingName(String),

    #[error("MCP server '{name}' does not declare a '{transport}' transport")]
    McpTransportNotDeclared {
        name: String,
        transport: &'static str,
    },

    #[error("MCP config at {0} is not a JSON object")]
    McpConfigNotObject(String),

    #[error("MCP server '{name}' is already configured in {path} with a different entry — pass --force to overwrite")]
    McpEntryConflict { name: String, path: String },

    #[error("could not locate user-scope config dir for {0}")]
    UserConfigDirMissing(&'static str),

    #[error("--user is not supported by the {0} target")]
    UserScopeUnsupported(&'static str),

    #[error("geniecode has no local target — use --scope remote")]
    GeniecodeLocalUnsupported,

    #[error("target '{0}' is not an MCP host — pick claude, copilot, opencode, or all")]
    McpNotSupported(&'static str),

    #[error("{0} remote install is not yet implemented")]
    RemoteNotImplemented(&'static str),
}
