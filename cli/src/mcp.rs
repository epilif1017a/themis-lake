//! MCP server manifest model + JSON-config merge.
//!
//! Source manifests live at `mcp-servers/<name>/mcp.toml`. Each MCP
//! target (Claude, Copilot, opencode) merges the chosen transport into
//! its own JSON config file (`.mcp.json`, `.vscode/mcp.json`,
//! `opencode.json`), keyed by server `name`.
//!
//! Merge semantics:
//! - Server not present → insert.
//! - Server present with identical entry → no-op.
//! - Server present with different entry → fail unless `force` is set.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::error::ThemisError;

/// Which transport to wire up. Required by `themis mcp configure` — the
/// CLI doesn't pick a default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Transport {
    Stdio,
    Http,
}

/// Which dialect of JSON entry to emit. Claude project + user configs both
/// follow Claude's shape (stdio is the implicit default — no `type` field);
/// VS Code requires explicit `type` on every entry; opencode uses `local`/
/// `remote` discriminants, an array-form `command`, and renames `env` to
/// `environment`.
#[derive(Clone, Copy, Debug)]
pub enum ConfigDialect {
    Claude,
    VsCode,
    Opencode,
}

/// Parsed `mcp.toml` for a single server. A manifest must declare at
/// least one transport; both may be declared and the caller picks one
/// via `themis mcp configure --transport`.
#[derive(Debug, Deserialize)]
pub struct Manifest {
    /// Stable identifier used as the key under `mcpServers` / `servers` in
    /// emitted config files. Required and non-empty.
    pub name: String,
    pub transport: ManifestTransports,
}

/// The set of transports a manifest may declare. At least one must be
/// `Some`; [`Manifest::parse`] enforces this.
#[derive(Debug, Deserialize)]
pub struct ManifestTransports {
    pub stdio: Option<StdioTransport>,
    pub http: Option<HttpTransport>,
}

/// Stdio-launched server: `command` plus optional `args` and `env`. An
/// optional `timeout` (milliseconds) is emitted only for hosts whose
/// config schema honors it — opencode today, which defaults to 5s and
/// therefore fails to boot slow servers (e.g. Rosetta-emulated Docker
/// containers on Apple Silicon).
#[derive(Debug, Deserialize)]
pub struct StdioTransport {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub timeout: Option<u64>,
}

/// HTTP server: `url` plus optional `headers` (often used to inject auth
/// tokens via `${TOKEN}`-style placeholders that the host resolves).
#[derive(Debug, Deserialize)]
pub struct HttpTransport {
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

impl Manifest {
    /// Parse a TOML manifest from `bytes`. `origin` is a label used in error
    /// messages — typically the source-relative path of the file.
    pub fn parse(bytes: &[u8], origin: &str) -> Result<Self> {
        let text = std::str::from_utf8(bytes)
            .with_context(|| format!("MCP manifest {origin} is not valid UTF-8"))?;
        let m: Manifest = toml::from_str(text)
            .with_context(|| format!("parsing MCP manifest {origin}"))?;
        if m.name.trim().is_empty() {
            return Err(ThemisError::McpManifestMissingName(origin.to_string()).into());
        }
        if m.transport.stdio.is_none() && m.transport.http.is_none() {
            return Err(ThemisError::McpManifestMissingTransport(m.name).into());
        }
        Ok(m)
    }

    /// Build the JSON entry for `transport` in `dialect`. Errors if the
    /// requested transport isn't declared on this manifest.
    pub fn entry(&self, transport: Transport, dialect: ConfigDialect) -> Result<Value> {
        match transport {
            Transport::Stdio => {
                let s = self.transport.stdio.as_ref().ok_or_else(|| {
                    ThemisError::McpTransportNotDeclared {
                        name: self.name.clone(),
                        transport: "stdio",
                    }
                })?;
                Ok(emit_stdio(s, dialect))
            }
            Transport::Http => {
                let h = self.transport.http.as_ref().ok_or_else(|| {
                    ThemisError::McpTransportNotDeclared {
                        name: self.name.clone(),
                        transport: "http",
                    }
                })?;
                let headers = translate_env_map(&h.headers, dialect);
                let mut obj = Map::new();
                match dialect {
                    ConfigDialect::Opencode => {
                        obj.insert("type".into(), json!("remote"));
                        obj.insert("url".into(), json!(h.url));
                        obj.insert("enabled".into(), json!(true));
                        if !headers.is_empty() {
                            obj.insert("headers".into(), json!(headers));
                        }
                    }
                    _ => {
                        obj.insert("type".into(), json!("http"));
                        obj.insert("url".into(), json!(h.url));
                        if !headers.is_empty() {
                            obj.insert("headers".into(), json!(headers));
                        }
                    }
                }
                Ok(Value::Object(obj))
            }
        }
    }
}

/// Emit a stdio entry in the target dialect. Pure: same `s` + same
/// `dialect` always produce byte-identical JSON, which the merge-dedup
/// path relies on.
fn emit_stdio(s: &StdioTransport, dialect: ConfigDialect) -> Value {
    let env = translate_env_map(&s.env, dialect);
    // `${HOME}` in command/args is resolved at configure time rather
    // than left for the host to expand: MCP hosts disagree on whether
    // command/args support env expansion (Claude Code only expands in
    // `env`, VS Code uses `${env:VAR}`, opencode varies). Baking the
    // absolute home path into the per-user JSON sidesteps all of that.
    // The substitution is a no-op when `${HOME}` is absent, so manifests
    // that don't use it still produce byte-identical output.
    let home = current_home();
    let command = expand_home(&s.command, home.as_deref());
    let args: Vec<String> = s.args.iter().map(|a| expand_home(a, home.as_deref())).collect();
    let mut obj = Map::new();
    match dialect {
        ConfigDialect::VsCode => {
            obj.insert("type".into(), json!("stdio"));
            obj.insert("command".into(), json!(command));
            if !args.is_empty() {
                obj.insert("args".into(), json!(args));
            }
            if !env.is_empty() {
                obj.insert("env".into(), json!(env));
            }
        }
        ConfigDialect::Opencode => {
            // opencode merges `command` + `args` into a single string
            // array, names the env block `environment`, and discriminates
            // on `type: "local"`. `timeout` is opencode-only — Claude
            // and VS Code silently ignore it, and opencode's 5s default
            // is too short for slow-booting servers like the
            // amd64-emulated ai-dev-kit container.
            let mut cmd = vec![json!(command)];
            cmd.extend(args.iter().map(|a| json!(a)));
            obj.insert("type".into(), json!("local"));
            obj.insert("command".into(), Value::Array(cmd));
            obj.insert("enabled".into(), json!(true));
            if !env.is_empty() {
                obj.insert("environment".into(), json!(env));
            }
            if let Some(ms) = s.timeout {
                obj.insert("timeout".into(), json!(ms));
            }
        }
        ConfigDialect::Claude => {
            obj.insert("command".into(), json!(command));
            if !args.is_empty() {
                obj.insert("args".into(), json!(args));
            }
            if !env.is_empty() {
                obj.insert("env".into(), json!(env));
            }
        }
    }
    Value::Object(obj)
}

/// Read the current user's home directory from `HOME` (falling back to
/// `USERPROFILE` on Windows). Returns `None` if neither is set —
/// callers leave `${HOME}` intact in that case so the failure is
/// visible rather than silently rendering `/.themis/config`.
fn current_home() -> Option<String> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|v| v.to_string_lossy().into_owned())
}

/// Substitute every `${HOME}` occurrence with `home`. When `home` is
/// `None` the placeholder passes through verbatim.
fn expand_home(s: &str, home: Option<&str>) -> String {
    if !s.contains("${HOME}") {
        return s.to_string();
    }
    let Some(home) = home else {
        return s.to_string();
    };
    s.replace("${HOME}", home)
}

/// Rewrite the manifest-standard `${VAR}` placeholder into the syntax
/// the target host actually expands at runtime. Without this each host
/// would receive the literal placeholder string instead of the resolved
/// value (opencode is the loudest about this — it merges the `env` /
/// `headers` map into `process.env` verbatim before exec'ing the
/// server, so a literal `${TOKEN}` overwrites the real host value).
///
/// Per-host syntax:
/// - Claude — `${VAR}` (already standard, pass through).
/// - VS Code — `${env:VAR}`.
/// - Opencode — `{env:VAR}`.
///
/// Only `${VAR}` (no surrounding whitespace, ASCII letters/digits/`_`)
/// is recognised. Anything else passes through untouched so manifest
/// authors can still embed literal `$` characters.
fn translate_env_placeholders(s: &str, dialect: ConfigDialect) -> String {
    match dialect {
        ConfigDialect::Claude => s.to_string(),
        ConfigDialect::VsCode => rewrite_placeholders(s, |name| format!("${{env:{name}}}")),
        ConfigDialect::Opencode => rewrite_placeholders(s, |name| format!("{{env:{name}}}")),
    }
}

/// Walk `s` and replace every `${IDENT}` occurrence with `render(IDENT)`.
/// IDENT must match `[A-Za-z_][A-Za-z0-9_]*`; any other `$…` sequence,
/// including unmatched `${` or `${1bad}`, is left untouched. Multibyte
/// characters outside `$…}` flow through unchanged.
fn rewrite_placeholders<F: Fn(&str) -> String>(s: &str, render: F) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(dollar) = rest.find('$') {
        out.push_str(&rest[..dollar]);
        let after = &rest[dollar..];
        // Need `${`. Other `$…` (including bare `$`) — push the `$` and move on.
        if !after.starts_with("${") {
            out.push('$');
            rest = &after[1..];
            continue;
        }
        let inside = &after[2..];
        let Some(close) = inside.find('}') else {
            out.push_str(after);
            rest = "";
            break;
        };
        let name = &inside[..close];
        if is_env_ident(name) {
            out.push_str(&render(name));
            rest = &inside[close + 1..];
        } else {
            // Malformed placeholder — preserve verbatim.
            out.push_str(&after[..close + 3]);
            rest = &inside[close + 1..];
        }
    }
    out.push_str(rest);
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

fn translate_env_map(
    map: &BTreeMap<String, String>,
    dialect: ConfigDialect,
) -> BTreeMap<String, String> {
    map.iter()
        .map(|(k, v)| (k.clone(), translate_env_placeholders(v, dialect)))
        .collect()
}

/// Outcome of merging one server entry into a config file.
#[derive(Debug)]
pub enum MergeOutcome {
    /// The server wasn't in the config; a new entry was added.
    Inserted,
    /// The server was already present with byte-identical config — no write.
    AlreadyConfigured,
    /// The server was present with different config; entry was overwritten
    /// because `--force` was set.
    Overwritten,
}

/// Upsert `entry` under `top_key.servers_subkey[name]` in the JSON file at
/// `path`. Creates the file (and parent dirs) if missing.
pub fn merge_into_config(
    path: &Path,
    servers_subkey: &str,
    name: &str,
    entry: Value,
    force: bool,
) -> Result<MergeOutcome> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }

    let mut root = read_json_or_empty(path)?;
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| ThemisError::McpConfigNotObject(path.display().to_string()))?;

    let servers = root_obj
        .entry(servers_subkey.to_string())
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| ThemisError::McpConfigNotObject(format!(
            "{} ({servers_subkey})",
            path.display()
        )))?;

    let outcome = match servers.get(name) {
        Some(existing) if existing == &entry => MergeOutcome::AlreadyConfigured,
        Some(_) if !force => {
            return Err(ThemisError::McpEntryConflict {
                name: name.to_string(),
                path: path.display().to_string(),
            }
            .into());
        }
        Some(_) => MergeOutcome::Overwritten,
        None => MergeOutcome::Inserted,
    };

    if !matches!(outcome, MergeOutcome::AlreadyConfigured) {
        servers.insert(name.to_string(), entry);
        let pretty = serde_json::to_string_pretty(&root)
            .context("serializing MCP config")?;
        std::fs::write(path, pretty)
            .with_context(|| format!("writing {}", path.display()))?;
    }

    Ok(outcome)
}

fn read_json_or_empty(path: &Path) -> Result<Value> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(Value::Object(Map::new())),
        Ok(s) => serde_json::from_str(&s)
            .with_context(|| format!("parsing {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Value::Object(Map::new())),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
name = "themis-lake"

[transport.stdio]
command = "themis-lake-mcp"
args = ["--mode", "prod"]
env = { LOG = "info", THEMIS_GIT_TOKEN = "${THEMIS_GIT_TOKEN}" }

[transport.http]
url = "https://example.com/mcp"
headers = { Authorization = "Bearer ${TOKEN}" }
"#;

    #[test]
    fn parses_manifest_and_emits_stdio_claude() {
        let m = Manifest::parse(SAMPLE.as_bytes(), "test").unwrap();
        let v = m.entry(Transport::Stdio, ConfigDialect::Claude).unwrap();
        assert_eq!(v["command"], "themis-lake-mcp");
        assert!(v.get("type").is_none());
        assert_eq!(v["args"][0], "--mode");
    }

    #[test]
    fn emits_stdio_vscode_with_type_field() {
        let m = Manifest::parse(SAMPLE.as_bytes(), "test").unwrap();
        let v = m.entry(Transport::Stdio, ConfigDialect::VsCode).unwrap();
        assert_eq!(v["type"], "stdio");
    }

    #[test]
    fn claude_passes_placeholders_through_unchanged() {
        let m = Manifest::parse(SAMPLE.as_bytes(), "test").unwrap();
        let stdio = m.entry(Transport::Stdio, ConfigDialect::Claude).unwrap();
        assert_eq!(stdio["env"]["THEMIS_GIT_TOKEN"], "${THEMIS_GIT_TOKEN}");
        let http = m.entry(Transport::Http, ConfigDialect::Claude).unwrap();
        assert_eq!(http["type"], "http");
        assert_eq!(http["headers"]["Authorization"], "Bearer ${TOKEN}");
    }

    #[test]
    fn vscode_rewrites_placeholders_to_dollar_env_form() {
        let m = Manifest::parse(SAMPLE.as_bytes(), "test").unwrap();
        let stdio = m.entry(Transport::Stdio, ConfigDialect::VsCode).unwrap();
        assert_eq!(stdio["env"]["THEMIS_GIT_TOKEN"], "${env:THEMIS_GIT_TOKEN}");
        let http = m.entry(Transport::Http, ConfigDialect::VsCode).unwrap();
        assert_eq!(http["headers"]["Authorization"], "Bearer ${env:TOKEN}");
    }

    #[test]
    fn opencode_rewrites_placeholders_to_brace_env_form() {
        let m = Manifest::parse(SAMPLE.as_bytes(), "test").unwrap();
        let stdio = m.entry(Transport::Stdio, ConfigDialect::Opencode).unwrap();
        assert_eq!(stdio["type"], "local");
        assert_eq!(stdio["enabled"], true);
        // opencode uses `environment`, not `env`.
        assert_eq!(stdio["environment"]["THEMIS_GIT_TOKEN"], "{env:THEMIS_GIT_TOKEN}");
        assert_eq!(stdio["environment"]["LOG"], "info");
        assert!(stdio.get("env").is_none());
        // command + args collapsed into a single array.
        assert_eq!(stdio["command"][0], "themis-lake-mcp");
        assert_eq!(stdio["command"][1], "--mode");
        assert_eq!(stdio["command"][2], "prod");
        assert!(stdio.get("args").is_none());

        let http = m.entry(Transport::Http, ConfigDialect::Opencode).unwrap();
        assert_eq!(http["type"], "remote");
        assert_eq!(http["headers"]["Authorization"], "Bearer {env:TOKEN}");
    }

    /// `timeout` in a stdio manifest is emitted only for opencode
    /// (its schema has a 5s default that's too short for slow-booting
    /// containers). Claude + VS Code entries stay unchanged.
    #[test]
    fn stdio_timeout_emitted_only_for_opencode() {
        let with_timeout = r#"
name = "slow-server"

[transport.stdio]
command = "docker"
args = ["run", "slow-image"]
timeout = 60000
"#;
        let m = Manifest::parse(with_timeout.as_bytes(), "test").unwrap();

        let opencode = m.entry(Transport::Stdio, ConfigDialect::Opencode).unwrap();
        assert_eq!(opencode["timeout"], 60000);

        let claude = m.entry(Transport::Stdio, ConfigDialect::Claude).unwrap();
        assert!(claude.get("timeout").is_none());

        let vscode = m.entry(Transport::Stdio, ConfigDialect::VsCode).unwrap();
        assert!(vscode.get("timeout").is_none());
    }

    /// A stdio manifest without `timeout` produces byte-identical output
    /// to what the CLI used to emit — no bare `"timeout": null` key.
    #[test]
    fn stdio_without_timeout_omits_field() {
        let m = Manifest::parse(SAMPLE.as_bytes(), "test").unwrap();
        let opencode = m.entry(Transport::Stdio, ConfigDialect::Opencode).unwrap();
        assert!(opencode.get("timeout").is_none());
    }

    #[test]
    fn rewrite_placeholders_leaves_malformed_and_literal_dollars_alone() {
        let render = |n: &str| format!("[{n}]");
        assert_eq!(rewrite_placeholders("hello", render), "hello");
        assert_eq!(rewrite_placeholders("$5 off", render), "$5 off");
        // Open `${` with no close — preserved verbatim.
        assert_eq!(rewrite_placeholders("${UNCLOSED", render), "${UNCLOSED");
        // Empty name — not a valid ident, left untouched.
        assert_eq!(rewrite_placeholders("${}", render), "${}");
        // Starts with a digit — not an ident, left untouched.
        assert_eq!(rewrite_placeholders("${1BAD}", render), "${1BAD}");
        // Mix of real + literal.
        assert_eq!(
            rewrite_placeholders("a ${A_B} $ ${C}", render),
            "a [A_B] $ [C]"
        );
    }

    #[test]
    fn expand_home_substitutes_known_home() {
        assert_eq!(
            expand_home("${HOME}/.themis/config", Some("/home/user")),
            "/home/user/.themis/config"
        );
        // Multiple occurrences all get replaced.
        assert_eq!(
            expand_home("${HOME}/a ${HOME}/b", Some("/h")),
            "/h/a /h/b"
        );
    }

    #[test]
    fn expand_home_passes_through_when_no_placeholder_or_no_home() {
        assert_eq!(expand_home("/abs/path", Some("/home/user")), "/abs/path");
        assert_eq!(expand_home("${HOME}/x", None), "${HOME}/x");
    }

    #[test]
    fn rejects_manifest_with_no_transport() {
        let bad = r#"name = "x"
[transport]
"#;
        let err = Manifest::parse(bad.as_bytes(), "test").unwrap_err();
        assert!(err.to_string().contains("transport"));
    }

    #[test]
    fn errors_when_requested_transport_missing() {
        let only_stdio = r#"name = "x"
[transport.stdio]
command = "c"
"#;
        let m = Manifest::parse(only_stdio.as_bytes(), "test").unwrap();
        assert!(m.entry(Transport::Http, ConfigDialect::Claude).is_err());
    }

    #[test]
    fn merge_inserts_new_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config.json");
        let entry = json!({"command": "c"});
        let outcome =
            merge_into_config(&cfg, "mcpServers", "foo", entry.clone(), false).unwrap();
        assert!(matches!(outcome, MergeOutcome::Inserted));
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(written["mcpServers"]["foo"], entry);
    }

    #[test]
    fn merge_noop_on_identical_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config.json");
        let entry = json!({"command": "c"});
        merge_into_config(&cfg, "mcpServers", "foo", entry.clone(), false).unwrap();
        let outcome =
            merge_into_config(&cfg, "mcpServers", "foo", entry, false).unwrap();
        assert!(matches!(outcome, MergeOutcome::AlreadyConfigured));
    }

    #[test]
    fn merge_conflict_requires_force() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config.json");
        merge_into_config(&cfg, "mcpServers", "foo", json!({"command": "a"}), false).unwrap();
        let err =
            merge_into_config(&cfg, "mcpServers", "foo", json!({"command": "b"}), false)
                .unwrap_err();
        assert!(err.to_string().contains("already configured"));
        let outcome =
            merge_into_config(&cfg, "mcpServers", "foo", json!({"command": "b"}), true).unwrap();
        assert!(matches!(outcome, MergeOutcome::Overwritten));
    }
}
