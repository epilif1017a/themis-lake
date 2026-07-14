//! Databricks Genie Code workspace target.
//!
//! Genie Code auto-discovers workspace-scoped assets at fixed paths under a
//! configurable workspace base (default `/Workspace`, matching Databricks'
//! documented layout):
//!
//! - `<base>/.assistant/skills/<relative-path>` — workspace skills. Each
//!   skill lives in its own subfolder with a `SKILL.md` and any support
//!   files. Uploaded with `--overwrite` because a stale skill file is
//!   never what the caller wants.
//! - `<base>/.assistant_workspace_instructions.md` — a single Markdown
//!   file holding workspace-wide guidelines. Genie Code only reads one
//!   instructions file, so this target requires the caller to pin down
//!   exactly one source instruction (via `--include NAME` when
//!   `instructions/` holds more than one file) and refuses to clobber an
//!   existing remote file unless `--force` is passed.
//!
//! Agents have no Genie Code equivalent — the doc points at `AGENTS.md` /
//! `CLAUDE.md` walked from the open file, which is a repo concern, not a
//! workspace one. The target reports `supports(Agent) = false` so the
//! install pipeline logs a `skipped — does not support agents` line
//! instead of failing.
//!
//! References:
//! - <https://docs.databricks.com/aws/en/genie-code/instructions>
//! - <https://docs.databricks.com/aws/en/genie-code/skills>
//!
//! Upload transport shells out to the official `databricks` CLI, which
//! must be installed and authenticated (e.g. via `databricks configure`,
//! `DATABRICKS_HOST` + `DATABRICKS_TOKEN`, or a profile in
//! `~/.databrickscfg`).
//!
//! Two knobs are read from `~/.themis/config` (via
//! [`crate::config`]): `THEMIS_GENIECODE_WORKSPACE_BASE` overrides the
//! `/Workspace` default prefix for uploads, and
//! `DATABRICKS_CONFIG_PROFILE` is forwarded as `databricks --profile` on
//! every invocation. Both are optional — leave them unset to accept the
//! defaults.

use std::io::Write;

use anyhow::{Context, Result};

use super::{InstallOpts, InstallTarget};
use crate::asset::{Asset, AssetKind};
use crate::config;
use crate::databricks_cli;
use crate::error::ThemisError;

const DEFAULT_WORKSPACE_BASE: &str = "/Workspace";
const SKILLS_SUBPATH: &str = ".assistant/skills";
const INSTRUCTIONS_FILENAME: &str = ".assistant_workspace_instructions.md";

/// Remote Databricks Genie Code workspace target.
pub struct GeniecodeRemote {
    workspace_base: String,
    profile: Option<String>,
    opts: InstallOpts,
}

impl GeniecodeRemote {
    /// Construct, verifying the `databricks` CLI is present. Reads the
    /// workspace-base override and Databricks profile from
    /// `~/.themis/config` — never from process env — so the CLI stays
    /// configurable from a single source of truth.
    pub fn try_new(opts: InstallOpts) -> Result<Self> {
        databricks_cli::ensure_available()?;
        let cfg = config::load().unwrap_or_default();
        let workspace_base = cfg
            .geniecode_workspace_base()
            .map(str::to_string)
            .unwrap_or_else(|| DEFAULT_WORKSPACE_BASE.to_string());
        let profile = cfg.databricks_profile().map(str::to_string);
        Ok(Self {
            workspace_base,
            profile,
            opts,
        })
    }

    fn base(&self) -> &str {
        self.workspace_base.trim_end_matches('/')
    }

    fn skill_path(&self, relative: &str) -> String {
        format!("{}/{}/{}", self.base(), SKILLS_SUBPATH, relative)
    }

    fn instructions_path(&self) -> String {
        format!("{}/{}", self.base(), INSTRUCTIONS_FILENAME)
    }

    fn cmd(&self) -> std::process::Command {
        let mut cmd = std::process::Command::new("databricks");
        if let Some(profile) = &self.profile {
            cmd.arg("--profile").arg(profile);
        }
        cmd
    }

    fn upload(&self, workspace_path: &str, content: &[u8]) -> Result<()> {
        if let Some(parent) = parent_dir(workspace_path) {
            self.ensure_dir(parent)?;
        }

        let mut tmp = tempfile::NamedTempFile::new().context("creating tempfile for upload")?;
        tmp.write_all(content)
            .context("writing tempfile for upload")?;
        tmp.flush().context("flushing tempfile for upload")?;

        let output = self
            .cmd()
            .args(["workspace", "import", "--format", "AUTO", "--overwrite"])
            .arg("--file")
            .arg(tmp.path())
            .arg(workspace_path)
            .output()
            .context("running 'databricks workspace import'")?;

        if !output.status.success() {
            anyhow::bail!(
                "databricks workspace import failed for {workspace_path}\n{}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(())
    }

    /// `databricks workspace import` refuses when the parent folder is
    /// missing, so create it up front. `mkdirs` is idempotent — it
    /// succeeds silently on an already-existing folder — so we can call
    /// it unconditionally without a probe.
    fn ensure_dir(&self, workspace_dir: &str) -> Result<()> {
        let output = self
            .cmd()
            .args(["workspace", "mkdirs"])
            .arg(workspace_dir)
            .output()
            .context("running 'databricks workspace mkdirs'")?;
        if !output.status.success() {
            anyhow::bail!(
                "databricks workspace mkdirs failed for {workspace_dir}\n{}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(())
    }

    /// True iff `workspace_path` currently exists in the workspace.
    fn exists(&self, workspace_path: &str) -> Result<bool> {
        let status = self
            .cmd()
            .args(["workspace", "get-status"])
            .arg(workspace_path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .context("running 'databricks workspace get-status'")?;
        Ok(status.success())
    }

    fn install_skill(&self, asset: &Asset) -> Result<String> {
        let workspace_path = self.skill_path(&asset.relative_path);
        self.upload(&workspace_path, &asset.content)?;
        Ok(workspace_path)
    }

    fn install_instruction(&self, asset: &Asset) -> Result<String> {
        let workspace_path = self.instructions_path();
        if !self.opts.force && self.exists(&workspace_path)? {
            return Err(ThemisError::WorkspaceInstructionsExists.into());
        }
        self.upload(&workspace_path, &asset.content)?;
        Ok(format!(
            "{workspace_path} (from {})",
            asset.relative_path
        ))
    }
}

impl InstallTarget for GeniecodeRemote {
    fn name(&self) -> &str {
        "geniecode (workspace)"
    }

    fn supports(&self, kind: AssetKind) -> bool {
        matches!(kind, AssetKind::Skill | AssetKind::Instruction)
    }

    /// Genie Code has a single workspace-instructions file, so accepting a
    /// batch of instruction sources would silently pick the last-written
    /// one. Require the caller to reduce the batch to one via `--include`
    /// instead, and fail fast before any upload happens.
    fn pre_install(&self, kind: AssetKind, assets: &[Asset]) -> Result<()> {
        if kind == AssetKind::Instruction && assets.len() > 1 {
            let names: Vec<String> = assets
                .iter()
                .map(|a| a.relative_path.clone())
                .collect();
            return Err(ThemisError::GeniecodeInstructionsAmbiguous {
                count: assets.len(),
                names: names.join(", "),
            }
            .into());
        }
        Ok(())
    }

    fn install(&self, asset: &Asset) -> Result<String> {
        match asset.kind {
            AssetKind::Skill => self.install_skill(asset),
            AssetKind::Instruction => self.install_instruction(asset),
            AssetKind::Agent | AssetKind::McpServer => {
                Err(ThemisError::GeniecodeKindUnsupported(asset.kind.folder()).into())
            }
        }
    }
}

/// Parent of a Databricks workspace path, always as forward-slash POSIX
/// (never touch `std::path` here — that would flip separators on Windows
/// and Databricks paths are canonical POSIX). Returns `None` for a
/// top-level path (nothing to create).
fn parent_dir(workspace_path: &str) -> Option<&str> {
    let (parent, _) = workspace_path.rsplit_once('/')?;
    if parent.is_empty() {
        None
    } else {
        Some(parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> GeniecodeRemote {
        GeniecodeRemote {
            workspace_base: "/Workspace".into(),
            profile: None,
            opts: InstallOpts::default(),
        }
    }

    fn instruction(name: &str) -> Asset {
        Asset {
            kind: AssetKind::Instruction,
            relative_path: name.into(),
            content: b"body".to_vec(),
        }
    }

    #[test]
    fn skill_path_uses_genie_code_layout() {
        assert_eq!(
            target().skill_path("create-table/SKILL.md"),
            "/Workspace/.assistant/skills/create-table/SKILL.md"
        );
    }

    #[test]
    fn instructions_path_uses_genie_code_layout() {
        assert_eq!(
            target().instructions_path(),
            "/Workspace/.assistant_workspace_instructions.md"
        );
    }

    #[test]
    fn trailing_slash_in_base_is_normalised() {
        let t = GeniecodeRemote {
            workspace_base: "/Workspace/".into(),
            profile: None,
            opts: InstallOpts::default(),
        };
        assert_eq!(
            t.instructions_path(),
            "/Workspace/.assistant_workspace_instructions.md"
        );
    }

    #[test]
    fn pre_install_accepts_single_instruction() {
        let assets = vec![instruction("AGENTS.md")];
        target().pre_install(AssetKind::Instruction, &assets).unwrap();
    }

    #[test]
    fn pre_install_accepts_empty_instruction_batch() {
        // Empty batch never reaches this hook in practice — the pipeline
        // short-circuits earlier — but the invariant is still "≤1", so
        // guard it explicitly.
        target().pre_install(AssetKind::Instruction, &[]).unwrap();
    }

    #[test]
    fn pre_install_rejects_multiple_instructions() {
        let assets = vec![instruction("a.md"), instruction("b.md")];
        let err = target()
            .pre_install(AssetKind::Instruction, &assets)
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("2"), "expected count in message, got: {msg}");
        assert!(msg.contains("a.md"), "expected filenames in message, got: {msg}");
        assert!(msg.contains("b.md"), "expected filenames in message, got: {msg}");
    }

    #[test]
    fn pre_install_does_not_gate_skills_batch_size() {
        let skills = vec![
            Asset {
                kind: AssetKind::Skill,
                relative_path: "a/SKILL.md".into(),
                content: b"x".to_vec(),
            },
            Asset {
                kind: AssetKind::Skill,
                relative_path: "b/SKILL.md".into(),
                content: b"y".to_vec(),
            },
        ];
        target().pre_install(AssetKind::Skill, &skills).unwrap();
    }

    #[test]
    fn parent_dir_strips_last_segment() {
        assert_eq!(
            parent_dir("/Workspace/.assistant/skills/create-table/SKILL.md"),
            Some("/Workspace/.assistant/skills/create-table")
        );
        assert_eq!(
            parent_dir("/Workspace/.assistant_workspace_instructions.md"),
            Some("/Workspace")
        );
    }

    #[test]
    fn parent_dir_of_root_or_single_segment_is_none() {
        // "/foo".rsplit_once('/') → Some(("", "foo")) — no meaningful parent.
        assert_eq!(parent_dir("/foo"), None);
        assert_eq!(parent_dir("foo"), None);
    }
}
