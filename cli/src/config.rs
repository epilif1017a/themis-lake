//! User-scope defaults stored at `~/.themis/config` in env-file format
//! (lines of `KEY=VALUE`, blanks and `#` comments allowed).
//!
//! Resolution order for the source pair, highest precedence first:
//!
//! 1. CLI flags (`--repo`, `--branch`)
//! 2. Environment (`THEMIS_REPO`, `THEMIS_BRANCH`)
//! 3. `~/.themis/config`
//!
//! The env-file format is deliberate: the same file is also handed to
//! `docker run --env-file` by the themis-lake MCP server's stdio
//! transport, so the CLI and the running server read the same source of
//! truth. Keys mirror the env vars the server consumes
//! (`THEMIS_GIT_OWNER`, `THEMIS_GIT_REPO`, `THEMIS_GIT_BRANCH`,
//! `THEMIS_GIT_TOKEN`). Two Genie-Code knobs
//! (`THEMIS_GENIECODE_WORKSPACE_BASE`, `DATABRICKS_CONFIG_PROFILE`) also
//! live here so the CLI doesn't have to consult process env at all.
//!
//! The file is written by `themis config set …` and seeded by the
//! `install.sh` one-liner on first install (only when absent).

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};

const FILE_NAME: &str = "config";
const DIR_NAME: &str = ".themis";

pub const KEY_OWNER: &str = "THEMIS_GIT_OWNER";
pub const KEY_REPO: &str = "THEMIS_GIT_REPO";
pub const KEY_BRANCH: &str = "THEMIS_GIT_BRANCH";
pub const KEY_TOKEN: &str = "THEMIS_GIT_TOKEN";
pub const KEY_DATABRICKS_PROFILE: &str = "DATABRICKS_CONFIG_PROFILE";
pub const KEY_GENIECODE_WORKSPACE_BASE: &str = "THEMIS_GENIECODE_WORKSPACE_BASE";

/// In-memory representation of the config file. Stores entries in a
/// stable order so round-tripping doesn't reshuffle the file.
#[derive(Debug, Default, Clone)]
pub struct Config {
    entries: BTreeMap<String, String>,
}

impl Config {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    pub fn owner(&self) -> Option<&str> {
        self.get(KEY_OWNER)
    }
    pub fn repo(&self) -> Option<&str> {
        self.get(KEY_REPO)
    }
    pub fn branch(&self) -> Option<&str> {
        self.get(KEY_BRANCH)
    }
    pub fn token(&self) -> Option<&str> {
        self.get(KEY_TOKEN)
    }
    pub fn databricks_profile(&self) -> Option<&str> {
        self.get(KEY_DATABRICKS_PROFILE)
    }
    pub fn geniecode_workspace_base(&self) -> Option<&str> {
        self.get(KEY_GENIECODE_WORKSPACE_BASE)
    }

    /// Combine owner + repo into the CLI's canonical `owner/repo` form.
    /// Returns `None` unless both halves are set.
    pub fn owner_repo(&self) -> Option<String> {
        match (self.owner(), self.repo()) {
            (Some(o), Some(r)) => Some(format!("{o}/{r}")),
            _ => None,
        }
    }
}

/// Path to `~/.themis/config`. Returns `None` if no home directory can
/// be located (extremely uncommon — used so a missing HOME on exotic CI
/// runners falls through to flags/env instead of erroring).
pub fn config_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(DIR_NAME).join(FILE_NAME))
}

/// Load the user-scope config, or an empty config if the file doesn't
/// exist. Malformed lines are a hard error so a typo doesn't silently
/// fall through to "no source configured".
pub fn load() -> Result<Config> {
    let Some(path) = config_path() else {
        return Ok(Config::default());
    };
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    parse(&text).with_context(|| format!("parsing {}", path.display()))
}

/// Write the config to `~/.themis/config`, creating the parent
/// directory if needed. Overwrites whatever is there.
pub fn save(cfg: &Config) -> Result<PathBuf> {
    let path = config_path().context(
        "could not locate home directory (set HOME or USERPROFILE) to write config",
    )?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let text = render(cfg);
    std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

/// Parse env-file text into a [`Config`]. Mirrors the subset of
/// `docker run --env-file` syntax we expose: bare `KEY=VALUE`, no
/// quoting, no escape sequences, no `export` prefix. Blank lines and
/// `#`-prefixed comments are ignored.
fn parse(text: &str) -> Result<Config> {
    let mut entries = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(anyhow!(
                "line {}: expected KEY=VALUE, got: {raw}",
                idx + 1
            ));
        };
        let key = key.trim();
        if !is_env_ident(key) {
            return Err(anyhow!(
                "line {}: invalid env-var name '{key}'",
                idx + 1
            ));
        }
        entries.insert(key.to_string(), value.trim().to_string());
    }
    Ok(Config { entries })
}

fn render(cfg: &Config) -> String {
    let mut out = String::new();
    out.push_str(
        "# themis CLI + MCP server config.\n\
         # Env-file format: consumed by `themis` and by the themis-lake\n\
         # MCP server via `docker run --env-file`. Edit with\n\
         # `themis config set …` or by hand.\n",
    );
    for (k, v) in &cfg.entries {
        out.push_str(k);
        out.push('=');
        out.push_str(v);
        out.push('\n');
    }
    out
}

fn is_env_ident(name: &str) -> bool {
    let mut it = name.bytes();
    match it.next() {
        Some(b) if b.is_ascii_alphabetic() || b == b'_' => {}
        _ => return false,
    }
    it.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_env_file() {
        let cfg = parse(
            "# comment\n\
             \n\
             THEMIS_GIT_OWNER=acme\n\
             THEMIS_GIT_REPO = themis-lake\n\
             THEMIS_GIT_BRANCH=trunk\n",
        )
        .unwrap();
        assert_eq!(cfg.owner(), Some("acme"));
        assert_eq!(cfg.repo(), Some("themis-lake"));
        assert_eq!(cfg.branch(), Some("trunk"));
        assert_eq!(cfg.owner_repo().as_deref(), Some("acme/themis-lake"));
    }

    #[test]
    fn round_trips_through_render_and_parse() {
        let mut cfg = Config::default();
        cfg.set(KEY_OWNER, "acme");
        cfg.set(KEY_REPO, "themis-lake");
        cfg.set(KEY_BRANCH, "trunk");
        cfg.set(KEY_TOKEN, "ghp_secret");
        let text = render(&cfg);
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.owner(), Some("acme"));
        assert_eq!(parsed.repo(), Some("themis-lake"));
        assert_eq!(parsed.branch(), Some("trunk"));
        assert_eq!(parsed.token(), Some("ghp_secret"));
    }

    #[test]
    fn rejects_invalid_lines() {
        assert!(parse("no_equals_sign").is_err());
        assert!(parse("123BAD=value").is_err());
        assert!(parse("=value").is_err());
    }

    #[test]
    fn owner_repo_returns_none_when_either_half_missing() {
        let mut cfg = Config::default();
        cfg.set(KEY_OWNER, "acme");
        assert_eq!(cfg.owner_repo(), None);
    }
}
