//! Local-folder source — walks `<root>/<kind>/` and reads asset files.

use std::path::Path;

use anyhow::{Context, Result};
use walkdir::WalkDir;

use super::{make_source, Source};
use crate::asset::{Asset, AssetKind};
use crate::error::ThemisError;
use crate::path_safety::is_unsafe;

/// Open a pre-existing local directory as a [`Source`]. Used by the
/// `--source-dir` test-only flag and by the `sync-aitools` maintainer
/// command; the public CLI never reaches this.
pub fn open(path: &Path) -> Result<Source> {
    if !path.exists() {
        return Err(ThemisError::SourceNotFound(path.to_path_buf()).into());
    }
    if !path.is_dir() {
        return Err(ThemisError::SourceNotDirectory(path.display().to_string()).into());
    }
    Ok(make_source(path.to_path_buf(), false, None))
}

/// Walk `<root>/<kind>/` and produce one [`Asset`] per file. The relative path
/// stored on each asset is *relative to the kind folder*, so `<root>/skills/foo/SKILL.md`
/// becomes `foo/SKILL.md`.
///
/// `follow_links` controls whether the walker descends into symlinked
/// directories — needed when the source tree symlinks asset folders to a
/// canonical store outside the kind root (e.g. `databricks aitools` output
/// consumed by the hidden `sync-aitools` command).
pub fn collect(root: &Path, kind: AssetKind, follow_links: bool) -> Result<Vec<Asset>> {
    let kind_root = root.join(kind.folder());
    if !kind_root.is_dir() {
        return Ok(Vec::new());
    }

    let mut assets = Vec::new();

    for entry in WalkDir::new(&kind_root)
        .follow_links(follow_links)
        .into_iter()
        .filter_entry(|e| !is_hidden(e))
    {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                eprintln!("  warning: skipping inaccessible path: {err}");
                continue;
            }
        };

        if !entry.file_type().is_file() {
            continue;
        }

        // MCP server dirs hold lots of unrelated files (source, Dockerfile,
        // README, …) — only `mcp.toml` is the install asset.
        if kind == AssetKind::McpServer
            && entry.path().file_name().and_then(|s| s.to_str()) != Some("mcp.toml")
        {
            continue;
        }

        let relative = entry
            .path()
            .strip_prefix(&kind_root)
            .context("stripping kind-root prefix")?
            .to_string_lossy()
            .replace('\\', "/");

        if relative.is_empty() || is_unsafe(&relative) {
            continue;
        }

        let content = std::fs::read(entry.path())
            .with_context(|| format!("reading {}", entry.path().display()))?;

        assets.push(Asset {
            kind,
            relative_path: relative,
            content,
        });
    }

    Ok(assets)
}

fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .is_some_and(|s| s != "." && s.starts_with('.'))
}
