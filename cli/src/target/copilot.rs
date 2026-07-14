//! GitHub Copilot Chat targets.
//!
//! Local layout (in the user's repo):
//! ```text
//! .github/skills/...
//! .github/instructions/...
//! .github/agents/...
//! .vscode/mcp.json    # MCP config — written by CopilotMcp
//! ```
//!
//! Remote install isn't implemented — Copilot manages chat customisations
//! per repo through `.github/`, so the local target already covers most
//! cases.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{
    format_mcp_outcome, home_dir, write_under, InstallOpts, InstallTarget, McpOpts, McpTarget,
};
use crate::asset::{Asset, AssetKind};
use crate::error::ThemisError;
use crate::mcp::{self, ConfigDialect, Manifest};

/// Local Copilot install target. With `--user`, writes under the VS Code
/// user directory (`~/Library/Application Support/Code/User/` on macOS,
/// etc.); otherwise under `<repo>/.github/`.
pub struct CopilotLocal {
    root: PathBuf,
}

impl CopilotLocal {
    pub fn new(repo_root: &Path, opts: InstallOpts) -> Result<Self> {
        let root = if opts.user_scope {
            vscode_user_dir()?
        } else {
            repo_root.join(".github")
        };
        Ok(Self { root })
    }
}

/// Per-OS path to the VS Code user-config directory holding `mcp.json`.
fn vscode_user_dir() -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        return Ok(home_dir("vscode")?
            .join("Library")
            .join("Application Support")
            .join("Code")
            .join("User"));
    }
    #[cfg(target_os = "linux")]
    {
        let base = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(x) => PathBuf::from(x),
            None => home_dir("vscode")?.join(".config"),
        };
        return Ok(base.join("Code").join("User"));
    }
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or(ThemisError::UserConfigDirMissing("vscode"))?;
        return Ok(appdata.join("Code").join("User"));
    }
    #[allow(unreachable_code)]
    Err(ThemisError::UserConfigDirMissing("vscode").into())
}

impl InstallTarget for CopilotLocal {
    fn name(&self) -> &str {
        "copilot (.github/)"
    }

    fn supports(&self, _kind: AssetKind) -> bool {
        true
    }

    fn install(&self, asset: &Asset) -> Result<String> {
        write_under(&self.root.join(asset.kind.folder()), asset)
    }
}

/// Remote Copilot install target — placeholder until GitHub exposes a
/// server-side management API for Copilot Chat customisations.
pub struct CopilotRemote;

impl CopilotRemote {
    pub fn new() -> Self {
        Self
    }
}

impl InstallTarget for CopilotRemote {
    fn name(&self) -> &str {
        "copilot (remote)"
    }

    fn supports(&self, _kind: AssetKind) -> bool {
        false
    }

    fn install(&self, _asset: &Asset) -> Result<String> {
        Err(ThemisError::RemoteNotImplemented("copilot").into())
    }
}

/// Copilot MCP configurator. Writes into `<repo>/.vscode/mcp.json` for
/// project scope, or `<vscode-user>/mcp.json` for user scope.
pub struct CopilotMcp {
    config_path: PathBuf,
    opts: McpOpts,
}

impl CopilotMcp {
    pub fn new(repo_root: &Path, opts: McpOpts) -> Result<Self> {
        let config_path = if opts.user_scope {
            vscode_user_dir()?.join("mcp.json")
        } else {
            repo_root.join(".vscode").join("mcp.json")
        };
        Ok(Self { config_path, opts })
    }
}

impl McpTarget for CopilotMcp {
    fn name(&self) -> &str {
        "copilot (mcp.json)"
    }

    fn configure_mcp(&self, manifest_path: &str, manifest_bytes: &[u8]) -> Result<String> {
        let manifest = Manifest::parse(manifest_bytes, manifest_path)?;
        let entry = manifest.entry(self.opts.transport, ConfigDialect::VsCode)?;
        let outcome = mcp::merge_into_config(
            &self.config_path,
            "servers",
            &manifest.name,
            entry,
            self.opts.force,
        )?;
        Ok(format_mcp_outcome(&self.config_path, &manifest.name, outcome))
    }
}
