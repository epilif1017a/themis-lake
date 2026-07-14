//! Claude Code targets.
//!
//! Local layout (in the user's repo):
//! ```text
//! .claude/skills/...
//! .claude/agents/...
//! CLAUDE.md           # instructions get appended here
//! .mcp.json           # MCP config — written by ClaudeMcp
//! ```
//!
//! Remote install is not yet implemented — the API for managing
//! project-level Claude assets across organizations is still in flux.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{format_mcp_outcome, home_dir, write_under, InstallOpts, InstallTarget, McpOpts, McpTarget};
use crate::asset::{Asset, AssetKind};
use crate::error::ThemisError;
use crate::mcp::{self, ConfigDialect, Manifest};

/// Local Claude Code install target. With `--user`, writes under
/// `~/.claude/`; otherwise under `<repo>/.claude/`.
pub struct ClaudeLocal {
    root: PathBuf,
    opts: InstallOpts,
}

impl ClaudeLocal {
    pub fn new(repo_root: &Path, opts: InstallOpts) -> Result<Self> {
        let root = if opts.user_scope {
            home_dir("claude")?.join(".claude")
        } else {
            repo_root.join(".claude")
        };
        Ok(Self { root, opts })
    }
}

impl InstallTarget for ClaudeLocal {
    fn name(&self) -> &str {
        "claude (.claude/)"
    }

    fn supports(&self, _kind: AssetKind) -> bool {
        true
    }

    fn install(&self, asset: &Asset) -> Result<String> {
        match asset.kind {
            AssetKind::Instruction => self.append_to_claude_md(asset),
            _ => write_under(&self.root.join(asset.kind.folder()), asset),
        }
    }
}

impl ClaudeLocal {
    /// Append `asset.content` to `<root>/CLAUDE.md`, separated by `\n\n---\n\n`.
    fn append_to_claude_md(&self, asset: &Asset) -> Result<String> {
        const SEPARATOR: &str = "\n\n---\n\n";

        std::fs::create_dir_all(&self.root)
            .with_context(|| format!("creating {}", self.root.display()))?;

        let claude_md = self.root.join("CLAUDE.md");
        let content = std::str::from_utf8(&asset.content)
            .with_context(|| format!("instruction {} is not valid UTF-8", asset.relative_path))?
            .trim();

        let existing = match std::fs::read_to_string(&claude_md) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                return Err(e).with_context(|| format!("reading {}", claude_md.display()));
            }
        };

        if claude_md_contains_chunk(&existing, content, SEPARATOR) {
            return Ok(format!(
                "CLAUDE.md (already contains {})",
                asset.relative_path
            ));
        }

        if !existing.is_empty() && !self.opts.force {
            return Err(ThemisError::ClaudeMdExists.into());
        }

        let new_content = if existing.is_empty() {
            content.to_string()
        } else {
            format!("{}{}{}", existing.trim_end(), SEPARATOR, content)
        };
        std::fs::write(&claude_md, new_content)
            .with_context(|| format!("writing {}", claude_md.display()))?;

        Ok(format!("CLAUDE.md (appended {})", asset.relative_path))
    }
}

/// Treat `existing` as a sequence of chunks separated by `separator` (the
/// same delimiter `append_to_claude_md` writes between appended
/// sections). Returns `true` only on an exact-match against one of those
/// chunks — never on a substring match.
fn claude_md_contains_chunk(existing: &str, content: &str, separator: &str) -> bool {
    if content.is_empty() {
        return true;
    }
    existing
        .split(separator)
        .any(|chunk| chunk.trim() == content)
}

/// Remote Claude install target — placeholder until the management API
/// stabilises.
pub struct ClaudeRemote;

impl ClaudeRemote {
    pub fn new() -> Self {
        Self
    }
}

impl InstallTarget for ClaudeRemote {
    fn name(&self) -> &str {
        "claude (remote)"
    }

    fn supports(&self, _kind: AssetKind) -> bool {
        false
    }

    fn install(&self, _asset: &Asset) -> Result<String> {
        Err(ThemisError::RemoteNotImplemented("claude").into())
    }
}

/// Claude MCP configurator. Writes into `<repo>/.mcp.json` for project
/// scope, or `~/.claude.json` for user scope.
pub struct ClaudeMcp {
    config_path: PathBuf,
    opts: McpOpts,
}

impl ClaudeMcp {
    pub fn new(repo_root: &Path, opts: McpOpts) -> Result<Self> {
        let config_path = if opts.user_scope {
            home_dir("claude")?.join(".claude.json")
        } else {
            repo_root.join(".mcp.json")
        };
        Ok(Self { config_path, opts })
    }
}

impl McpTarget for ClaudeMcp {
    fn name(&self) -> &str {
        "claude (.mcp.json)"
    }

    fn configure_mcp(&self, manifest_path: &str, manifest_bytes: &[u8]) -> Result<String> {
        let manifest = Manifest::parse(manifest_bytes, manifest_path)?;
        let entry = manifest.entry(self.opts.transport, ConfigDialect::Claude)?;
        let outcome = mcp::merge_into_config(
            &self.config_path,
            "mcpServers",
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
        assert!(claude_md_contains_chunk(
            &existing,
            "Use prettier and eslint.",
            SEP,
        ));
        assert!(claude_md_contains_chunk(&existing, "Run lints in CI.", SEP));
    }

    #[test]
    fn dedup_does_not_substring_match() {
        let existing = "Use prettier and eslint.";
        assert!(!claude_md_contains_chunk(existing, "Use prettier.", SEP));
    }

    #[test]
    fn dedup_ignores_trailing_whitespace_in_existing_chunks() {
        let existing = format!("Block A.   {SEP}Block B.\n\n");
        assert!(claude_md_contains_chunk(&existing, "Block A.", SEP));
        assert!(claude_md_contains_chunk(&existing, "Block B.", SEP));
    }
}
