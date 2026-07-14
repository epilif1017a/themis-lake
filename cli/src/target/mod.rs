//! Target writers — where assets get installed.
//!
//! There are two independent contracts. [`InstallTarget`] writes file
//! assets (skills, agents, instructions) into the user's repo or user
//! profile. [`McpTarget`] merges an MCP server manifest into the host's
//! MCP JSON config. They live side-by-side because most hosts implement
//! both, but a target may implement only one (e.g. Genie Code does
//! installs, not MCP config).
//!
//! The CLI has two verbs that map 1:1 to these traits:
//! - `themis install` → [`InstallTarget::install`]
//! - `themis mcp configure` → [`McpTarget::configure_mcp`]

pub mod claude;
pub mod copilot;
pub mod geniecode;
pub mod opencode;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::asset::{Asset, AssetKind};
use crate::error::ThemisError;
use crate::mcp::{MergeOutcome, Transport};
use crate::path_safety::is_unsafe;

/// Whether installs go to the user's local repo or to a remote workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Local,
    Remote,
}

/// Target identifier — used by `--target` selectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum TargetId {
    Claude,
    Copilot,
    Opencode,
    Geniecode,
    /// All targets that support the requested scope/kind combination.
    All,
}

/// Options for `themis install`. Apply to file-asset writes; not relevant
/// to MCP config edits.
#[derive(Clone, Debug, Default)]
pub struct InstallOpts {
    /// Overwrite the destination instead of failing when it already
    /// exists. For most kinds this is per-file; for instructions
    /// (CLAUDE.md / AGENTS.md) the existing file's content is appended
    /// to rather than truncated.
    pub force: bool,
    /// Install into the assistant's user-profile folder (e.g.
    /// `~/.claude/`) instead of the repo (e.g. `<repo>/.claude/`).
    pub user_scope: bool,
}

/// Options for `themis mcp configure`.
#[derive(Clone, Debug)]
pub struct McpOpts {
    /// Overwrite an existing entry that differs from the one being
    /// installed; without this an attempted change is a hard error.
    pub force: bool,
    /// Write into the assistant's user-profile MCP config
    /// (e.g. `~/.claude.json`) instead of the repo-local one
    /// (e.g. `<repo>/.mcp.json`).
    pub user_scope: bool,
    /// Which transport to wire up.
    pub transport: Transport,
}

/// Writes file assets into a destination.
pub trait InstallTarget {
    /// Display name shown in logs.
    fn name(&self) -> &str;

    /// Whether this target accepts a given asset kind.
    fn supports(&self, kind: AssetKind) -> bool;

    /// Precondition check run once per (kind, target) pair before any
    /// [`install`] call. Default is a no-op; targets that impose
    /// batch-level constraints (e.g. Genie Code accepts at most one
    /// instructions file per install because the workspace only has one
    /// `.assistant_workspace_instructions.md`) override this to fail
    /// fast before uploading anything.
    fn pre_install(&self, _kind: AssetKind, _assets: &[Asset]) -> Result<()> {
        Ok(())
    }

    /// Install one asset; returns a human-readable description of where
    /// it landed (used by the CLI for the success line).
    fn install(&self, asset: &Asset) -> Result<String>;
}

/// Merges an MCP server manifest into the host's MCP JSON config.
pub trait McpTarget {
    /// Display name shown in logs.
    fn name(&self) -> &str;

    /// Parse `manifest_bytes` (a `mcp.toml`) and merge the resulting
    /// entry into this target's config file. `manifest_path` is a label
    /// used in error messages.
    fn configure_mcp(&self, manifest_path: &str, manifest_bytes: &[u8]) -> Result<String>;
}

/// Resolve a [`TargetId`] + [`Scope`] for `themis install`. Genie Code is
/// remote-only and the `All` selector excludes it from local fan-out.
pub fn resolve_install(
    id: TargetId,
    scope: Scope,
    repo_root: &Path,
    opts: InstallOpts,
) -> Result<Vec<Box<dyn InstallTarget>>> {
    match (id, scope) {
        (TargetId::Claude, Scope::Local) => Ok(vec![Box::new(claude::ClaudeLocal::new(
            repo_root, opts,
        )?)]),
        (TargetId::Claude, Scope::Remote) => Ok(vec![Box::new(claude::ClaudeRemote::new())]),
        (TargetId::Copilot, Scope::Local) => Ok(vec![Box::new(copilot::CopilotLocal::new(
            repo_root, opts,
        )?)]),
        (TargetId::Copilot, Scope::Remote) => Ok(vec![Box::new(copilot::CopilotRemote::new())]),
        (TargetId::Opencode, Scope::Local) => Ok(vec![Box::new(opencode::OpencodeLocal::new(
            repo_root, opts,
        )?)]),
        (TargetId::Opencode, Scope::Remote) => Ok(vec![Box::new(opencode::OpencodeRemote::new())]),
        (TargetId::Geniecode, Scope::Local) => {
            Err(ThemisError::GeniecodeLocalUnsupported.into())
        }
        (TargetId::Geniecode, Scope::Remote) => {
            if opts.user_scope {
                return Err(ThemisError::UserScopeUnsupported("geniecode").into());
            }
            Ok(vec![Box::new(geniecode::GeniecodeRemote::try_new(opts)?)])
        }
        (TargetId::All, Scope::Local) => Ok(vec![
            Box::new(claude::ClaudeLocal::new(repo_root, opts.clone())?),
            Box::new(copilot::CopilotLocal::new(repo_root, opts.clone())?),
            Box::new(opencode::OpencodeLocal::new(repo_root, opts)?),
        ]),
        (TargetId::All, Scope::Remote) => {
            let mut out: Vec<Box<dyn InstallTarget>> = vec![
                Box::new(claude::ClaudeRemote::new()),
                Box::new(copilot::CopilotRemote::new()),
                Box::new(opencode::OpencodeRemote::new()),
            ];
            if !opts.user_scope {
                match geniecode::GeniecodeRemote::try_new(opts) {
                    Ok(t) => out.push(Box::new(t)),
                    Err(e) => eprintln!("  note: skipping geniecode target ({e})"),
                }
            }
            Ok(out)
        }
    }
}

/// Resolve a [`TargetId`] for `themis mcp configure`. MCP is local-only
/// (it edits the host's on-disk config), so [`Scope`] isn't part of the
/// signature. Genie Code isn't an MCP host, so it's omitted from `All`.
pub fn resolve_mcp(
    id: TargetId,
    repo_root: &Path,
    opts: McpOpts,
) -> Result<Vec<Box<dyn McpTarget>>> {
    match id {
        TargetId::Claude => Ok(vec![Box::new(claude::ClaudeMcp::new(repo_root, opts)?)]),
        TargetId::Copilot => Ok(vec![Box::new(copilot::CopilotMcp::new(repo_root, opts)?)]),
        TargetId::Opencode => Ok(vec![Box::new(opencode::OpencodeMcp::new(repo_root, opts)?)]),
        TargetId::Geniecode => Err(ThemisError::McpNotSupported("geniecode").into()),
        TargetId::All => Ok(vec![
            Box::new(claude::ClaudeMcp::new(repo_root, opts.clone())?),
            Box::new(copilot::CopilotMcp::new(repo_root, opts.clone())?),
            Box::new(opencode::OpencodeMcp::new(repo_root, opts)?),
        ]),
    }
}

/// Write `asset` under `base`, mirroring the asset's relative path. Refuses
/// to write any path that fails the [`is_unsafe`] check.
pub fn write_under(base: &Path, asset: &Asset) -> Result<String> {
    if is_unsafe(&asset.relative_path) {
        return Err(ThemisError::UnsafePath(asset.relative_path.clone()).into());
    }
    let dest = base.join(&asset.relative_path);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating directory {}", parent.display()))?;
    }
    std::fs::write(&dest, &asset.content)
        .with_context(|| format!("writing {}", dest.display()))?;
    Ok(dest.display().to_string())
}

/// Cross-platform home directory. `HOME` on Unix, `USERPROFILE` on Windows.
/// `tool_name` is only used to label the error if neither is set.
pub(crate) fn home_dir(tool_name: &'static str) -> Result<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| ThemisError::UserConfigDirMissing(tool_name).into())
}

/// Format a one-line summary of an MCP merge: e.g. `path/.mcp.json (added foo)`.
pub(crate) fn format_mcp_outcome(path: &Path, name: &str, outcome: MergeOutcome) -> String {
    let verb = match outcome {
        MergeOutcome::Inserted => "added",
        MergeOutcome::AlreadyConfigured => "already configured",
        MergeOutcome::Overwritten => "overwrote",
    };
    format!("{} ({verb} {name})", path.display())
}
