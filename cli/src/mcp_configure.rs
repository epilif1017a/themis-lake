//! `themis mcp configure` — read `mcp-servers/*/mcp.toml` from a source
//! and merge entries into one or more MCP-host JSON configs.
//!
//! Distinct from `themis install` because MCP setup edits a JSON config
//! file rather than copying files into kind-specific folders, and takes
//! a `--transport` parameter that the install verb doesn't need.

use std::collections::HashSet;
use std::path::Path;

use anyhow::Result;
use owo_colors::OwoColorize;

use crate::asset::AssetKind;
use crate::error::ThemisError;
use crate::source::SourceCtx;
use crate::target::{resolve_mcp, McpOpts, TargetId};

/// Fan out over every `mcp-servers/<name>/mcp.toml` in the source and
/// configure each target's MCP JSON. `include`, when non-empty, filters
/// to manifests whose top path segment matches one of the supplied
/// names.
pub fn run(
    src: SourceCtx<'_>,
    target_id: TargetId,
    include: &[String],
    repo_root: &Path,
    opts: McpOpts,
) -> Result<()> {
    println!(
        "{} {} from {}",
        "→".bright_cyan(),
        "themis mcp configure".bold(),
        src.label.dimmed(),
    );

    let targets = resolve_mcp(target_id, repo_root, opts)?;

    if targets.is_empty() {
        println!("  {}", "no targets resolved — nothing to do".yellow());
        return Ok(());
    }

    let include_set: Option<HashSet<&str>> = if include.is_empty() {
        None
    } else {
        Some(include.iter().map(String::as_str).collect())
    };

    let mut assets = src.source.collect(AssetKind::McpServer)?;
    if let Some(names) = &include_set {
        assets.retain(|a| {
            let top = a.relative_path.split('/').next().unwrap_or(&a.relative_path);
            names.contains(top) || names.contains(a.relative_path.as_str())
        });
    }

    if assets.is_empty() {
        println!("  {} no MCP manifests found in source", "·".dimmed());
        return Ok(());
    }

    println!(
        "\n  {} {} ({})",
        "▸".bright_cyan(),
        "mcp-servers".bold(),
        assets.len()
    );

    let mut writes = 0usize;
    let mut errors: Vec<(String, anyhow::Error)> = Vec::new();

    for target in &targets {
        println!("    {} {}", "→".green(), target.name().bold());
        for asset in &assets {
            match target.configure_mcp(&asset.relative_path, &asset.content) {
                Ok(location) => {
                    println!("      {} {}", "✓".green(), location);
                    writes += 1;
                }
                Err(err) => {
                    println!(
                        "      {} {} {}",
                        "✗".red(),
                        asset.relative_path,
                        format!("({err})").red()
                    );
                    errors.push((asset.relative_path.clone(), err));
                }
            }
        }
    }

    println!(
        "\n{} configured {} entries, {} write(s)",
        "✓".green().bold(),
        assets.len() * targets.len(),
        writes,
    );

    if !errors.is_empty() {
        println!("\n{} errors occurred:", "⚠".yellow().bold());
        for (path, err) in &errors {
            println!("  {} {}: {}", "✗".red(), path, err);
        }
        return Err(ThemisError::InstallationsFailed(errors.len()).into());
    }

    Ok(())
}
