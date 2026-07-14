//! Opencode targets.
//!
//! Local layout (in the user's repo):
//! ```text
//! .opencode/skills/...
//! .opencode/agents/...
//! AGENTS.md           # instructions get appended here
//! opencode.json       # MCP config — written by OpencodeMcp
//! ```
//!
//! User-scope (`--user`) maps under `~/.config/opencode/` (or
//! `$XDG_CONFIG_HOME/opencode/` on Linux); the `AGENTS.md` file in user
//! scope lives at `~/.config/opencode/AGENTS.md`.
//!
//! Remote install is not yet implemented — opencode has no central asset
//! registry the way Databricks Genie Code does.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{
    format_mcp_outcome, home_dir, write_under, InstallOpts, InstallTarget, McpOpts, McpTarget,
};
use crate::asset::{Asset, AssetKind};
use crate::error::ThemisError;
use crate::mcp::{self, ConfigDialect, Manifest};

/// Local opencode install target. With `--user`, writes under
/// `~/.config/opencode/`; otherwise into the repo (`.opencode/` for
/// folder assets, `AGENTS.md` at the repo root).
pub struct OpencodeLocal {
    opencode_dir: PathBuf,
    agents_md: PathBuf,
    opts: InstallOpts,
}

impl OpencodeLocal {
    pub fn new(repo_root: &Path, opts: InstallOpts) -> Result<Self> {
        if opts.user_scope {
            let cfg_root = user_config_dir()?;
            Ok(Self {
                opencode_dir: cfg_root.clone(),
                agents_md: cfg_root.join("AGENTS.md"),
                opts,
            })
        } else {
            Ok(Self {
                opencode_dir: repo_root.join(".opencode"),
                agents_md: repo_root.join("AGENTS.md"),
                opts,
            })
        }
    }
}

/// Per-OS path to the opencode user-config directory (where global
/// `opencode.json`, `AGENTS.md`, `agents/`, `skills/`, etc. live).
fn user_config_dir() -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let base = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(x) => PathBuf::from(x),
            None => home_dir("opencode")?.join(".config"),
        };
        return Ok(base.join("opencode"));
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(home_dir("opencode")?.join(".config").join("opencode"))
    }
}

impl InstallTarget for OpencodeLocal {
    fn name(&self) -> &str {
        "opencode (.opencode/)"
    }

    fn supports(&self, _kind: AssetKind) -> bool {
        true
    }

    fn install(&self, asset: &Asset) -> Result<String> {
        match asset.kind {
            AssetKind::Instruction => self.append_to_agents_md(asset),
            _ => write_under(&self.opencode_dir.join(asset.kind.folder()), asset),
        }
    }
}

impl OpencodeLocal {
    fn append_to_agents_md(&self, asset: &Asset) -> Result<String> {
        const SEPARATOR: &str = "\n\n---\n\n";

        if let Some(parent) = self.agents_md.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }

        let content = std::str::from_utf8(&asset.content)
            .with_context(|| format!("instruction {} is not valid UTF-8", asset.relative_path))?
            .trim();

        let existing = match std::fs::read_to_string(&self.agents_md) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                return Err(e).with_context(|| format!("reading {}", self.agents_md.display()));
            }
        };

        if agents_md_contains_chunk(&existing, content, SEPARATOR) {
            return Ok(format!(
                "AGENTS.md (already contains {})",
                asset.relative_path
            ));
        }

        if !existing.is_empty() && !self.opts.force {
            return Err(ThemisError::AgentsMdExists.into());
        }

        let new_content = if existing.is_empty() {
            content.to_string()
        } else {
            format!("{}{}{}", existing.trim_end(), SEPARATOR, content)
        };
        std::fs::write(&self.agents_md, new_content)
            .with_context(|| format!("writing {}", self.agents_md.display()))?;

        Ok(format!("AGENTS.md (appended {})", asset.relative_path))
    }
}

fn agents_md_contains_chunk(existing: &str, content: &str, separator: &str) -> bool {
    if content.is_empty() {
        return true;
    }
    existing
        .split(separator)
        .any(|chunk| chunk.trim() == content)
}

/// Remote opencode install target — placeholder. Opencode has no central
/// API for pushing assets to a workspace yet.
pub struct OpencodeRemote;

impl OpencodeRemote {
    pub fn new() -> Self {
        Self
    }
}

impl InstallTarget for OpencodeRemote {
    fn name(&self) -> &str {
        "opencode (remote)"
    }

    fn supports(&self, _kind: AssetKind) -> bool {
        false
    }

    fn install(&self, _asset: &Asset) -> Result<String> {
        Err(ThemisError::RemoteNotImplemented("opencode").into())
    }
}

/// Opencode MCP configurator. Writes into `<repo>/opencode.json` for
/// project scope, or `~/.config/opencode/opencode.json` for user scope.
pub struct OpencodeMcp {
    config_path: PathBuf,
    opts: McpOpts,
}

impl OpencodeMcp {
    pub fn new(repo_root: &Path, opts: McpOpts) -> Result<Self> {
        let config_path = if opts.user_scope {
            user_config_dir()?.join("opencode.json")
        } else {
            repo_root.join("opencode.json")
        };
        Ok(Self { config_path, opts })
    }
}

impl McpTarget for OpencodeMcp {
    fn name(&self) -> &str {
        "opencode (opencode.json)"
    }

    fn configure_mcp(&self, manifest_path: &str, manifest_bytes: &[u8]) -> Result<String> {
        let manifest = Manifest::parse(manifest_bytes, manifest_path)?;
        let entry = manifest.entry(self.opts.transport, ConfigDialect::Opencode)?;
        let outcome = mcp::merge_into_config(
            &self.config_path,
            "mcp",
            &manifest.name,
            entry,
            self.opts.force,
        )?;
        Ok(format_mcp_outcome(&self.config_path, &manifest.name, outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEP: &str = "\n\n---\n\n";

    #[test]
    fn dedup_treats_existing_as_separator_delimited_chunks() {
        let existing = format!("Use prettier and eslint.{SEP}Run lints in CI.");
        assert!(agents_md_contains_chunk(
            &existing,
            "Use prettier and eslint.",
            SEP,
        ));
        assert!(agents_md_contains_chunk(&existing, "Run lints in CI.", SEP));
    }

    #[test]
    fn dedup_does_not_substring_match() {
        let existing = "Use prettier and eslint.";
        assert!(!agents_md_contains_chunk(existing, "Use prettier.", SEP));
    }
}
