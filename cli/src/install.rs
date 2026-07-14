//! `themis install` — fetch from a source and write to one or more targets.

use std::collections::HashSet;
use std::path::Path;

use anyhow::Result;
use owo_colors::OwoColorize;

use crate::asset::{Asset, AssetKind};
use crate::error::ThemisError;
use crate::source::SourceCtx;
use crate::target::{resolve_install, InstallOpts, Scope, TargetId};

/// Run a single install: walk the already-resolved source, resolve the
/// targets, and write every asset of every requested kind into every
/// target that supports it.
///
/// `kinds` is the asset kinds to fan out over (usually one; three for
/// `install all`). `include`, when non-empty, filters to assets whose
/// top segment or full relative path matches one of the supplied names.
pub fn run(
    scope: Scope,
    kinds: &[AssetKind],
    src: SourceCtx<'_>,
    target_id: TargetId,
    include: &[String],
    repo_root: &Path,
    opts: InstallOpts,
) -> Result<()> {
    let scope_label = match scope {
        Scope::Local => "local".bright_blue().to_string(),
        Scope::Remote => "remote".bright_magenta().to_string(),
    };
    println!(
        "{} {} {} from {}",
        "→".bright_cyan(),
        "themis install".bold(),
        scope_label,
        src.label.dimmed(),
    );

    let targets = resolve_install(target_id, scope, repo_root, opts)?;

    if targets.is_empty() {
        println!("  {}", "no targets resolved — nothing to do".yellow());
        return Ok(());
    }

    let include_set: Option<HashSet<&str>> = if include.is_empty() {
        None
    } else {
        Some(include.iter().map(String::as_str).collect())
    };

    let mut total_assets = 0usize;
    let mut total_writes = 0usize;
    let mut all_errors: Vec<(String, anyhow::Error)> = Vec::new();

    for kind in kinds {
        let mut assets = src.source.collect(*kind)?;

        if let Some(names) = &include_set {
            assets.retain(|a| {
                let top = a.relative_path.split('/').next().unwrap_or(&a.relative_path);
                names.contains(top) || names.contains(a.relative_path.as_str())
            });
        }

        if assets.is_empty() {
            println!(
                "  {} no {} found in source",
                "·".dimmed(),
                kind.folder().dimmed()
            );
            continue;
        }
        total_assets += assets.len();

        println!(
            "\n  {} {} ({})",
            "▸".bright_cyan(),
            kind.folder().bold(),
            assets.len()
        );

        for target in &targets {
            if !target.supports(*kind) {
                println!(
                    "    {} {} skipped — does not support {}",
                    "·".dimmed(),
                    target.name().dimmed(),
                    kind.folder()
                );
                continue;
            }
            println!("    {} {}", "→".green(), target.name().bold());
            if let Err(err) = target.pre_install(*kind, &assets) {
                println!("      {} {}", "✗".red(), format!("{err}").red());
                all_errors.push((format!("{}:{}", target.name(), kind.folder()), err));
                continue;
            }
            write_assets(
                |asset| target.install(asset),
                &assets,
                "      ",
                &mut total_writes,
                &mut all_errors,
            );
        }
    }

    println!(
        "\n{} installed {} asset(s), {} write(s)",
        "✓".green().bold(),
        total_assets,
        total_writes,
    );

    if !all_errors.is_empty() {
        println!("\n{} errors occurred:", "⚠".yellow().bold());
        for (path, err) in &all_errors {
            println!("  {} {}: {}", "✗".red(), path, err);
        }
        return Err(ThemisError::InstallationsFailed(all_errors.len()).into());
    }

    Ok(())
}

/// Run `writer` against every asset, accumulating successes into `writes` and
/// failures into `errors`. Each outcome is printed with the supplied `indent`
/// prefix so callers can control their own column.
///
/// Factored out so the `install` and `sync-aitools` flows share a single
/// per-asset write loop instead of two near-duplicate copies.
pub(crate) fn write_assets<F>(
    mut writer: F,
    assets: &[Asset],
    indent: &str,
    writes: &mut usize,
    errors: &mut Vec<(String, anyhow::Error)>,
) where
    F: FnMut(&Asset) -> Result<String>,
{
    for asset in assets {
        match writer(asset) {
            Ok(location) => {
                println!("{}{} {}", indent, "✓".green(), location);
                *writes += 1;
            }
            Err(err) => {
                println!(
                    "{}{} {} {}",
                    indent,
                    "✗".red(),
                    asset.relative_path,
                    format!("({err})").red()
                );
                errors.push((asset.relative_path.clone(), err));
            }
        }
    }
}

