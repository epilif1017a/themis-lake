//! `themis` — wire AI assets (skills, instructions, agents, MCP servers)
//! from a GitHub branch into one or more AI assistants.
//!
//! Two verbs, kept separate because they do different things:
//!
//! - `themis install <skills|instructions|agents|all>` — copies file
//!   assets into per-target folders (e.g. `.claude/skills/`), and
//!   appends rules files (`CLAUDE.md`, `AGENTS.md`). No JSON editing.
//! - `themis mcp configure` — merges every `mcp-servers/*/mcp.toml` from
//!   the source into the target's MCP JSON config (`.mcp.json`,
//!   `.vscode/mcp.json`, `opencode.json`).
//!
//! ## Quick reference
//!
//! ```text
//! themis install <skills|instructions|agents|all> \
//!   --repo <owner/repo> --branch <name> \
//!   [--scope local|remote] \
//!   [--target claude|copilot|opencode|geniecode|all] \
//!   [--include <name>]... \
//!   [--dir <path>] [--user] [--force]
//!
//! themis mcp configure \
//!   --repo <owner/repo> --branch <name> \
//!   --transport <stdio|http> \
//!   [--target claude|copilot|opencode|all] \
//!   [--include <name>]... \
//!   [--dir <path>] [--user] [--force]
//! ```
//!
//! ### Source
//!
//! The CLI always pulls assets from a public or private GitHub repo:
//! it shallow-clones `https://github.com/<owner>/<repo>` at the chosen
//! `--branch` into a tempdir. Both `--repo` and `--branch` are
//! required — there are no defaults. The cloned tree must contain
//! top-level `skills/`, `instructions/`, `agents/`, and/or
//! `mcp-servers/` folders; anything outside those is ignored.
//!
//! `--branch <name>` is required on every invocation — there is no
//! default. This is deliberate: it prevents a fork that uses `main` from
//! silently reading from a non-existent `master`, and it eliminates a
//! whole class of "I pushed to my fork but the CLI installed from
//! upstream" bugs. No local-path source is supported (by design, to
//! keep the CLI surface tiny).
//!
//! ### Examples
//!
//! ```sh
//! # Copy this repo's skills, agents, and instructions into every
//! # supported local assistant.
//! themis install all --repo myorg/themis-lake --branch master --target all
//!
//! # Pull from a feature branch.
//! themis install skills --repo myorg/themis-lake \
//!   --branch new-skills --target claude
//!
//! # Wire the themis-lake MCP server into opencode.json.
//! themis mcp configure --repo myorg/themis-lake --branch master \
//!   --target opencode --transport stdio --include themis-lake
//! ```

mod aitools;
mod asset;
mod config;
mod databricks_cli;
mod error;
mod install;
mod mcp;
mod mcp_configure;
mod path_safety;
mod source;
mod target;

use std::path::PathBuf;

use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand, ValueEnum};

use crate::asset::AssetKind;
use crate::mcp::Transport;
use crate::source::{Source, SourceCtx};
use crate::target::{InstallOpts, McpOpts, Scope, TargetId};

/// CLI for installing skills, instructions, agents, and MCP-server
/// wiring into AI assistants.
#[derive(Parser)]
#[command(name = "themis", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Copy file assets (skills, instructions, agents) from a GitHub
    /// branch into one or more targets.
    Install(InstallArgs),

    /// Configure an MCP host (Claude, Copilot, opencode) by merging
    /// `mcp-servers/*/mcp.toml` entries into its JSON config.
    Mcp {
        #[command(subcommand)]
        action: McpAction,
    },

    /// Manage the user-scope defaults stored in `~/.themis/config`
    /// (so `--repo` / `--branch` don't have to be passed every time).
    /// The same file is consumed by the themis-lake MCP server via
    /// `docker run --env-file`.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Sync the Databricks AI dev-kit skill catalog into `<repo>/skills/`.
    /// Hidden — maintainer-only command for vendoring upstream skills.
    #[command(hide = true)]
    SyncAitools(SyncAitoolsArgs),
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Print the resolved config (file contents + which env vars are set).
    Show,
    /// Print the path to the config file (`~/.themis/config`).
    Path,
    /// Update entries in the config file.
    Set(ConfigSetArgs),
}

#[derive(clap::Args)]
struct ConfigSetArgs {
    /// `owner/repo` to use as the default source. Written as
    /// `THEMIS_GIT_OWNER` + `THEMIS_GIT_REPO`.
    #[arg(long, value_name = "OWNER/REPO")]
    repo: Option<String>,

    /// Branch to use as the default source. Written as
    /// `THEMIS_GIT_BRANCH`.
    #[arg(long, value_name = "NAME")]
    branch: Option<String>,

    /// GitHub PAT (Contents: read on the source repo) that the
    /// themis-lake MCP server uses to fetch wiki + skills at startup.
    /// Written as `THEMIS_GIT_TOKEN`.
    #[arg(long, value_name = "TOKEN")]
    themis_git_token: Option<String>,

    /// Name of the `~/.databrickscfg` profile the ai-dev-kit MCP
    /// wrapper reads to mint an OAuth token at launch. Written as
    /// `DATABRICKS_CONFIG_PROFILE`.
    #[arg(long, value_name = "NAME")]
    databricks_profile: Option<String>,

    /// Workspace path prefix Genie Code uploads land under (default
    /// `/Workspace`). Written as `THEMIS_GENIECODE_WORKSPACE_BASE`.
    #[arg(long, value_name = "PATH")]
    geniecode_workspace_base: Option<String>,
}

#[derive(Subcommand)]
enum McpAction {
    /// Merge MCP server entries from a GitHub branch into the target's
    /// MCP JSON config.
    Configure(McpConfigureArgs),
}

/// Source-selection flags shared by `install` and `mcp configure`.
///
/// Public surface: `--repo owner/repo --branch name`. Both are required
/// — no default branch — so a fork on `main` cannot silently miss
/// against an upstream `master`. The CLI clones
/// `https://github.com/<repo>` at the chosen branch into a tempdir.
///
/// Hidden surface: `--source-dir <path>` overrides the GitHub fetch and
/// reads from a pre-existing directory tree. Integration tests use
/// this; the public `--help` does not advertise it.
#[derive(clap::Args, Clone)]
struct SourceArgs {
    /// GitHub repository in `owner/repo` form. The CLI shallow-clones
    /// `https://github.com/<owner>/<repo>` at `--branch`. Falls back to
    /// `THEMIS_REPO` env, then `~/.themis/config`.
    #[arg(long, value_name = "OWNER/REPO")]
    repo: Option<String>,

    /// Branch to clone. Falls back to `THEMIS_BRANCH` env, then
    /// `~/.themis/config`. No built-in default — a fork on `main`
    /// must configure itself rather than silently miss an upstream
    /// `master`.
    #[arg(long, value_name = "NAME")]
    branch: Option<String>,

    /// Test-only: read assets from this directory instead of cloning
    /// from GitHub. Mutually exclusive with `--repo`/`--branch`.
    #[arg(long, value_name = "PATH", hide = true)]
    source_dir: Option<PathBuf>,
}

/// Source pair resolved by layering flag > env > config file.
struct ResolvedSource {
    repo: String,
    branch: String,
}

impl SourceArgs {
    /// Resolve into a usable [`Source`]. Honours `--source-dir` first
    /// (test-only escape hatch) and otherwise layers the GitHub source
    /// pair as flag → env (`THEMIS_REPO` / `THEMIS_BRANCH`) →
    /// `~/.themis/config`. Hard-errors with an actionable hint
    /// when nothing supplies a repo or branch.
    ///
    /// The required-XOR-exclusive check against `--source-dir` is
    /// hand-written rather than expressed via clap's `ArgGroup`:
    /// `--source-dir` is `hide = true` (test-only) and surfacing it in
    /// clap-emitted error messages would defeat the purpose of hiding it.
    fn resolve(&self) -> Result<Source> {
        if self.source_dir.is_some() && (self.repo.is_some() || self.branch.is_some()) {
            return Err(anyhow!("--repo/--branch and --source-dir are mutually exclusive"));
        }
        if let Some(dir) = &self.source_dir {
            return Source::from_local_dir(dir);
        }
        let resolved = self.resolve_pair()?;
        Source::from_github(&resolved.repo, &resolved.branch)
    }

    /// Short label for the `→ themis install local from <label>` line.
    fn label(&self) -> String {
        if let Some(dir) = &self.source_dir {
            return dir.display().to_string();
        }
        match self.resolve_pair() {
            Ok(p) => format!("github.com/{}@{}", p.repo, p.branch),
            Err(_) => "<unset>".into(),
        }
    }

    /// Pure resolution of `(repo, branch)` — flag > env > config file.
    /// Splitting this out of [`resolve`] keeps [`label`] able to render
    /// a useful string without paying for a git clone.
    fn resolve_pair(&self) -> Result<ResolvedSource> {
        let cfg = config::load().unwrap_or_default();

        let repo = self
            .repo
            .clone()
            .or_else(|| std::env::var("THEMIS_REPO").ok().filter(|s| !s.is_empty()))
            .or_else(|| cfg.owner_repo());

        let branch = self
            .branch
            .clone()
            .or_else(|| std::env::var("THEMIS_BRANCH").ok().filter(|s| !s.is_empty()))
            .or_else(|| cfg.branch().map(str::to_string));

        match (repo, branch) {
            (Some(repo), Some(branch)) => Ok(ResolvedSource { repo, branch }),
            (None, _) => Err(anyhow!(
                "no source repo configured — pass --repo OWNER/REPO, set THEMIS_REPO, \
                 or run `themis config set --repo OWNER/REPO --branch NAME`"
            )),
            (Some(_), None) => Err(anyhow!(
                "no source branch configured — pass --branch NAME, set THEMIS_BRANCH, \
                 or run `themis config set --branch NAME`"
            )),
        }
    }
}

#[derive(clap::Args)]
struct InstallArgs {
    /// Which kind of asset to install.
    #[arg(value_enum)]
    kind: InstallKind,

    #[command(flatten)]
    source: SourceArgs,

    /// Whether to install into the local repo or into a remote workspace.
    #[arg(long, value_enum, default_value_t = ScopeArg::Local)]
    scope: ScopeArg,

    /// Which target(s) to install into.
    #[arg(long, short = 't', value_enum, default_value_t = TargetId::All)]
    target: TargetId,

    /// Include only assets with these exact names (relative paths).
    /// Can be specified multiple times: -i create-table -i create-metric
    #[arg(long, short = 'i', value_name = "NAME")]
    include: Vec<String>,

    /// Target directory for local installations (defaults to current directory).
    #[arg(long, short = 'd')]
    dir: Option<String>,

    /// Force overwrite of existing files (e.g., CLAUDE.md, AGENTS.md).
    #[arg(long)]
    force: bool,

    /// Install into the assistant's user-profile folder instead of the
    /// repo (`~/.claude/` for Claude, the VS Code user dir for Copilot,
    /// `~/.config/opencode/` for opencode). Not supported by remote
    /// targets (e.g. Genie Code).
    #[arg(long)]
    user: bool,
}

#[derive(clap::Args)]
struct McpConfigureArgs {
    #[command(flatten)]
    source: SourceArgs,

    /// Which MCP host(s) to configure.
    #[arg(long, short = 't', value_enum, default_value_t = TargetId::All)]
    target: TargetId,

    /// Which transport from `mcp.toml` to wire up.
    #[arg(long, value_enum)]
    transport: Transport,

    /// Include only manifests whose folder name matches one of these.
    #[arg(long, short = 'i', value_name = "NAME")]
    include: Vec<String>,

    /// Target directory for the MCP config file (defaults to current directory).
    #[arg(long, short = 'd')]
    dir: Option<String>,

    /// Overwrite a conflicting MCP entry that's already in the config.
    #[arg(long)]
    force: bool,

    /// Write into the assistant's user-profile MCP config
    /// (`~/.claude.json`, `<vscode-user>/mcp.json`,
    /// `~/.config/opencode/opencode.json`).
    #[arg(long)]
    user: bool,
}

#[derive(clap::Args)]
struct SyncAitoolsArgs {
    /// Repo root to write `skills/` into (defaults to current directory).
    #[arg(long, short = 'd')]
    dir: Option<String>,

    /// Include skills marked experimental in the upstream aitools catalog.
    #[arg(long)]
    experimental: bool,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum InstallKind {
    Skills,
    Instructions,
    Agents,
    /// Install skills, instructions, and agents. MCP-server wiring is a
    /// separate verb (`themis mcp configure`).
    All,
}

impl InstallKind {
    fn expand(self) -> &'static [AssetKind] {
        match self {
            InstallKind::Skills => &[AssetKind::Skill],
            InstallKind::Instructions => &[AssetKind::Instruction],
            InstallKind::Agents => &[AssetKind::Agent],
            InstallKind::All => AssetKind::ALL,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum ScopeArg {
    /// Write into the user's local repository (default).
    Local,
    /// Push to a remote workspace API.
    Remote,
}

impl From<ScopeArg> for Scope {
    fn from(s: ScopeArg) -> Self {
        match s {
            ScopeArg::Local => Scope::Local,
            ScopeArg::Remote => Scope::Remote,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Install(args) => {
            let repo_root = resolve_dir(args.dir)?;
            let source = args.source.resolve()?;
            let source_label = args.source.label();
            let opts = InstallOpts {
                force: args.force,
                user_scope: args.user,
            };
            install::run(
                args.scope.into(),
                args.kind.expand(),
                SourceCtx { source: &source, label: &source_label },
                args.target,
                &args.include,
                &repo_root,
                opts,
            )
        }
        Command::Mcp { action } => match action {
            McpAction::Configure(args) => {
                let repo_root = resolve_dir(args.dir)?;
                let source = args.source.resolve()?;
                let source_label = args.source.label();
                let opts = McpOpts {
                    force: args.force,
                    user_scope: args.user,
                    transport: args.transport,
                };
                mcp_configure::run(
                    SourceCtx { source: &source, label: &source_label },
                    args.target,
                    &args.include,
                    &repo_root,
                    opts,
                )
            }
        },
        Command::Config { action } => run_config(action),
        Command::SyncAitools(args) => {
            let repo_root = resolve_dir(args.dir)?;
            aitools::run(&repo_root, args.experimental)
        }
    }
}

fn run_config(action: ConfigAction) -> Result<()> {
    use owo_colors::OwoColorize;
    match action {
        ConfigAction::Path => {
            let path = config::config_path()
                .ok_or_else(|| anyhow!("could not locate home directory (set HOME or USERPROFILE)"))?;
            println!("{}", path.display());
            Ok(())
        }
        ConfigAction::Show => {
            let path = config::config_path()
                .ok_or_else(|| anyhow!("could not locate home directory (set HOME or USERPROFILE)"))?;
            let cfg = config::load()?;
            println!("{} {}", "config file:".dimmed(), path.display());
            println!(
                "  {} {}",
                "repo               =".dimmed(),
                cfg.owner_repo().as_deref().unwrap_or("<unset>")
            );
            println!(
                "  {} {}",
                "branch             =".dimmed(),
                cfg.branch().unwrap_or("<unset>")
            );
            println!(
                "  {} {}",
                "token              =".dimmed(),
                if cfg.token().is_some() { "<set>" } else { "<unset>" }
            );
            println!(
                "  {} {}",
                "databricks profile =".dimmed(),
                cfg.databricks_profile().unwrap_or("<unset>")
            );
            println!(
                "  {} {}",
                "geniecode base     =".dimmed(),
                cfg.geniecode_workspace_base().unwrap_or("<unset>")
            );
            if let Ok(v) = std::env::var("THEMIS_REPO") {
                if !v.is_empty() {
                    println!("  {} THEMIS_REPO={v}", "env override:".dimmed());
                }
            }
            if let Ok(v) = std::env::var("THEMIS_BRANCH") {
                if !v.is_empty() {
                    println!("  {} THEMIS_BRANCH={v}", "env override:".dimmed());
                }
            }
            Ok(())
        }
        ConfigAction::Set(args) => {
            if args.repo.is_none()
                && args.branch.is_none()
                && args.themis_git_token.is_none()
                && args.databricks_profile.is_none()
                && args.geniecode_workspace_base.is_none()
            {
                return Err(anyhow!(
                    "nothing to set — pass --repo OWNER/REPO and/or --branch NAME \
                     and/or --themis-git-token TOKEN and/or --databricks-profile NAME \
                     and/or --geniecode-workspace-base PATH"
                ));
            }
            let mut cfg = config::load()?;
            if let Some(repo) = args.repo {
                let (owner, name) = split_owner_repo(&repo)?;
                cfg.set(config::KEY_OWNER, owner);
                cfg.set(config::KEY_REPO, name);
            }
            if let Some(branch) = args.branch {
                cfg.set(config::KEY_BRANCH, branch);
            }
            if let Some(token) = args.themis_git_token {
                cfg.set(config::KEY_TOKEN, token);
            }
            if let Some(profile) = args.databricks_profile {
                cfg.set(config::KEY_DATABRICKS_PROFILE, profile);
            }
            if let Some(base) = args.geniecode_workspace_base {
                cfg.set(config::KEY_GENIECODE_WORKSPACE_BASE, base);
            }
            let path = config::save(&cfg)?;
            println!(
                "{} {} {}",
                "✓".green().bold(),
                "wrote".dimmed(),
                path.display()
            );
            println!(
                "  repo               = {}",
                cfg.owner_repo().as_deref().unwrap_or("<unset>")
            );
            println!(
                "  branch             = {}",
                cfg.branch().unwrap_or("<unset>")
            );
            println!(
                "  token              = {}",
                if cfg.token().is_some() { "<set>" } else { "<unset>" }
            );
            println!(
                "  databricks profile = {}",
                cfg.databricks_profile().unwrap_or("<unset>")
            );
            println!(
                "  geniecode base     = {}",
                cfg.geniecode_workspace_base().unwrap_or("<unset>")
            );
            Ok(())
        }
    }
}

/// Split a CLI-supplied `owner/repo` into its two halves. Both must be
/// non-empty; anything else is a hard error so the config file never
/// ends up with `THEMIS_GIT_OWNER=` or `THEMIS_GIT_REPO=` set to a junk
/// value.
fn split_owner_repo(s: &str) -> Result<(String, String)> {
    let (owner, name) = s
        .split_once('/')
        .ok_or_else(|| anyhow!("--repo must be in OWNER/REPO form, got: {s}"))?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return Err(anyhow!("--repo must be in OWNER/REPO form, got: {s}"));
    }
    Ok((owner.to_string(), name.to_string()))
}

fn resolve_dir(dir: Option<String>) -> Result<std::path::PathBuf> {
    Ok(match dir {
        Some(d) => std::path::PathBuf::from(d),
        None => std::env::current_dir()?,
    })
}
