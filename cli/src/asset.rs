//! In-memory asset model.
//!
//! An [`Asset`] is a single file that has been resolved from a
//! [`crate::source::Source`] and is ready to be written by an
//! [`crate::target::InstallTarget`]. The [`AssetKind`] enum is what
//! each target uses to pick the correct destination folder / API
//! endpoint. MCP-server manifests are handled separately by
//! [`crate::target::McpTarget`] via `themis mcp configure` — they're
//! still loaded from the source as `AssetKind::McpServer`, but never
//! flow through `InstallTarget`.

use std::fmt;

/// What an asset is — drives target-specific destination paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind {
    Skill,
    Instruction,
    Agent,
    McpServer,
}

impl AssetKind {
    /// Asset kinds that `themis install all` should fan out over.
    pub const ALL: &'static [AssetKind] =
        &[AssetKind::Skill, AssetKind::Instruction, AssetKind::Agent];

    /// Folder name (e.g. `skills`, `instructions`, `agents`) used in source
    /// layouts and most target layouts.
    pub fn folder(self) -> &'static str {
        match self {
            AssetKind::Skill => "skills",
            AssetKind::Instruction => "instructions",
            AssetKind::Agent => "agents",
            AssetKind::McpServer => "mcp-servers",
        }
    }
}

impl fmt::Display for AssetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.folder())
    }
}

/// A resolved asset: bytes plus where they should live, relative to a target's
/// asset-kind root.
pub struct Asset {
    /// What flavor of asset this is — drives where the target writes it.
    pub kind: AssetKind,
    /// Path relative to the kind's root (e.g. `create-table/SKILL.md`).
    pub relative_path: String,
    /// Raw file bytes, written verbatim by writers. UTF-8 is not enforced
    /// here — instruction handlers validate it when they read text.
    pub content: Vec<u8>,
}
