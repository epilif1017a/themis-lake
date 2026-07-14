//! Platform-only `sync-aitools` command — pulls the Databricks AI dev-kit
//! skill catalog into `<repo>/skills/` so platform engineers can vendor
//! upstream skills into this repo.
//!
//! Shells out to `databricks aitools install --scope project --agents
//! claude-code` inside a tempdir, then copies the resulting
//! `.claude/skills/` tree to `<repo>/skills/`. Requires the official
//! `databricks` CLI (v0.300+, where `aitools` is available).
//!
//! This command is intentionally hidden from `themis --help` — it's a
//! maintainer-facing tool, not a platform-user one.

use std::path::Path;

use anyhow::{Context, Result};
use owo_colors::OwoColorize;

use crate::asset::AssetKind;
use crate::databricks_cli;
use crate::error::ThemisError;
use crate::install::write_assets;
use crate::source::local;
use crate::target::write_under;

/// Sync the Databricks AI dev-kit skill catalog into `<repo_root>/skills/`.
/// If `experimental` is set, include skills marked experimental upstream.
pub fn run(repo_root: &Path, experimental: bool) -> Result<()> {
    println!(
        "{} {} skills from Databricks AI dev-kit{}",
        "→".bright_cyan(),
        "themis sync-aitools".bold(),
        if experimental {
            " (including experimental)".dimmed().to_string()
        } else {
            String::new()
        },
    );

    let tmp = fetch_into_tempdir(experimental)?;
    let aitools_root = tmp.path().join(".claude");
    if !aitools_root.is_dir() {
        return Err(ThemisError::AitoolsNoOutput(aitools_root).into());
    }

    // aitools materializes each skill as a symlink under .claude/skills/<name>
    // pointing at <tempdir>/.databricks/aitools/skills/<name>; follow links so
    // the walker reads the actual skill bodies.
    let assets = local::collect(&aitools_root, AssetKind::Skill, true)?;
    if assets.is_empty() {
        println!("  {} no skills found in aitools output", "·".dimmed());
        return Ok(());
    }

    let dest_root = repo_root.join(AssetKind::Skill.folder());
    std::fs::create_dir_all(&dest_root)
        .with_context(|| format!("creating {}", dest_root.display()))?;

    println!(
        "\n  {} {} ({}) → {}",
        "▸".bright_cyan(),
        "skills".bold(),
        assets.len(),
        dest_root.display(),
    );

    let mut writes = 0usize;
    let mut errors: Vec<(String, anyhow::Error)> = Vec::new();
    write_assets(
        |asset| write_under(&dest_root, asset),
        &assets,
        "    ",
        &mut writes,
        &mut errors,
    );

    println!(
        "\n{} synced {} skill file(s)",
        "✓".green().bold(),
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

fn fetch_into_tempdir(experimental: bool) -> Result<tempfile::TempDir> {
    databricks_cli::ensure_available()?;

    let tmp = tempfile::tempdir().context("creating tempdir for databricks aitools install")?;

    let mut cmd = std::process::Command::new("databricks");
    cmd.args([
        "aitools",
        "install",
        "--scope",
        "project",
        "--agents",
        "claude-code",
    ]);
    if experimental {
        cmd.arg("--experimental");
    }
    let output = cmd
        .current_dir(tmp.path())
        .output()
        .context("running 'databricks aitools install'")?;

    if !output.status.success() {
        // stdout → stdout, stderr → stderr, so log redirection works as expected.
        print!("{}", String::from_utf8_lossy(&output.stdout));
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(ThemisError::AitoolsInstallFailed {
            code: output.status.code().unwrap_or(-1),
        }
        .into());
    }

    Ok(tmp)
}
