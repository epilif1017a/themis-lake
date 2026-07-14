//! Process-wide configuration resolved once at startup from environment.
//!
//! Two surfaces live here:
//!   - Python interpreter site directory.
//!   - Content source — which backend (GitHub branch or local checkout) the
//!     wiki + skills are loaded from. The snapshot is built synchronously
//!     during [`init`] so a bad token or wrong branch surfaces immediately
//!     as a non-zero process exit, not lazily on the first user request.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};

use crate::source::{Backend, GitHubBackend, LocalBackend, Source};

/// Top-level repo directory holding wiki markdown. Shared by every backend
/// and by the MCP resource layer so paths stay consistent.
pub const WIKI_PREFIX: &str = "wiki";

/// Fully-resolved configuration produced by [`Config::from_env`]. `main`
/// destructures this to run each field to its right home: `transport`
/// picks the serve loop, everything else feeds [`init`] via [`InitConfig`].
#[derive(Debug)]
pub struct Config {
    pub python_site: PathBuf,
    pub source: SourceConfig,
    pub cache_ttl: Duration,
    pub transport: TransportConfig,
}

/// The subset of [`Config`] [`init`] actually consumes. Splitting it out
/// lets `main` move the transport out of the config without cloning, and
/// makes the ownership boundary between "process startup" and "content
/// snapshot bootstrap" explicit at the type level.
#[derive(Debug)]
pub struct InitConfig {
    pub python_site: PathBuf,
    pub source: SourceConfig,
    pub cache_ttl: Duration,
}

/// Which MCP transport the server should serve on. `Stdio` is the default
/// for the local Docker path (one process per client, stdin/stdout are the
/// JSON-RPC channel). `Http` is for hosted deployments — most notably
/// Databricks Apps, which serves a Streamable-HTTP `/mcp` endpoint on the
/// port the platform injects via `$DATABRICKS_APP_PORT`.
///
/// `bind` is the raw `host:port` string. Kept as a String (rather than a
/// pre-parsed `SocketAddr`) so `TcpListener::bind` can accept hostnames
/// like `localhost` and normalize IPv6 forms (`::1`, `::`) via
/// `ToSocketAddrs`. Validation happens at config load via a resolution
/// probe, so bad values still fail fast before `init` spends seconds
/// fetching the wiki.
#[derive(Debug)]
pub enum TransportConfig {
    Stdio,
    Http { bind: String },
}

/// Which content backend to build at startup. Branches on `THEMIS_SOURCE`;
/// each variant carries everything that backend needs.
#[derive(Debug)]
pub enum SourceConfig {
    GitHub {
        owner: String,
        repo: String,
        branch: String,
        token: String,
    },
    Local {
        root: PathBuf,
    },
}

impl Config {
    /// Read every config knob from the process environment. Returns `Err` if
    /// a required variable is missing/empty or `THEMIS_SOURCE` names an
    /// unknown backend — callers (`main`) propagate the error to exit
    /// non-zero before the server starts handling traffic.
    pub fn from_env() -> Result<Self> {
        let python_site = env_path("THEMIS_PYTHON_SITE", "/app/python-site");
        let cache_ttl = env_duration("THEMIS_CACHE_TTL_SECS", 1800);
        let provider = std::env::var("THEMIS_SOURCE")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "github".to_string());

        let source = match provider.as_str() {
            "github" => SourceConfig::GitHub {
                owner: require_env("THEMIS_GIT_OWNER")?,
                repo: require_env("THEMIS_GIT_REPO")?,
                branch: require_env("THEMIS_GIT_BRANCH")?,
                token: require_env("THEMIS_GIT_TOKEN")?,
            },
            "local" => SourceConfig::Local {
                root: require_env_path("THEMIS_LOCAL_ROOT")?,
            },
            other => return Err(anyhow!("unknown THEMIS_SOURCE: {other}")),
        };

        let transport = transport_from_env()?;

        Ok(Self {
            python_site,
            source,
            cache_ttl,
            transport,
        })
    }

}

impl SourceConfig {
    /// Materialise the configured backend (constructing the reqwest client
    /// for GitHub, or just wrapping the root path for Local). Kept separate
    /// from [`init`] so tests can build a backend without touching the
    /// global `OnceLock`s.
    pub fn build_backend(&self) -> Result<Backend> {
        Ok(match self {
            SourceConfig::GitHub {
                owner,
                repo,
                branch,
                token,
            } => Backend::GitHub(GitHubBackend::new(
                owner.clone(),
                repo.clone(),
                branch.clone(),
                token,
            )?),
            SourceConfig::Local { root } => Backend::Local(LocalBackend::new(root.clone())),
        })
    }
}

/// Read a required env var, treating both "unset" and "set to empty string"
/// as errors. The empty-string check exists because some orchestrators (e.g.
/// `docker -e VAR` with no value) inject empty strings.
fn require_env(var: &str) -> Result<String> {
    std::env::var(var)
        .with_context(|| format!("required env var {var} is not set"))
        .and_then(|v| {
            if v.is_empty() {
                Err(anyhow!("required env var {var} is empty"))
            } else {
                Ok(v)
            }
        })
}

/// Same as [`require_env`] but converts the value to a [`PathBuf`].
fn require_env_path(var: &str) -> Result<PathBuf> {
    require_env(var).map(PathBuf::from)
}

/// Read an optional path env var, falling back to `default` if unset.
fn env_path(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default))
}

/// Resolve `THEMIS_TRANSPORT` (`stdio` | `http`, defaulting to `stdio`) plus
/// the HTTP bind address. The port lookup order is:
///
///   1. `THEMIS_HTTP_PORT` — the explicit knob for local dev / smoke tests.
///   2. `DATABRICKS_APP_PORT` — the platform-injected port on Databricks
///      Apps ([docs][1] say it is *dynamically assigned*, not necessarily
///      8000). We read it directly so `app.yaml` doesn't need a fragile
///      `value: $DATABRICKS_APP_PORT` bridge.
///   3. `8000` — a sensible default for hand-run instances.
///
/// The bind string is validated via `to_socket_addrs()` at config load — a
/// bad host/port fails fast before `init` spends seconds fetching the
/// wiki. Bracket-wrapping is applied for bare IPv6 addresses so
/// `THEMIS_HTTP_HOST=::1` produces `[::1]:8000` rather than the
/// unparseable `::1:8000`.
///
/// [1]: https://docs.databricks.com/aws/en/dev-tools/databricks-apps/system-env
fn transport_from_env() -> Result<TransportConfig> {
    let raw = env_or("THEMIS_TRANSPORT", "stdio");
    match raw.as_str() {
        "stdio" => Ok(TransportConfig::Stdio),
        "http" => {
            let host = env_or("THEMIS_HTTP_HOST", "0.0.0.0");
            let port = env_string("THEMIS_HTTP_PORT")
                .or_else(|| env_string("DATABRICKS_APP_PORT"))
                .unwrap_or_else(|| "8000".to_string());
            // Bare IPv6 needs bracketing so `host:port` parses; hostnames
            // and IPv4 pass through unchanged.
            let bind = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]:{port}")
            } else {
                format!("{host}:{port}")
            };
            // Probe resolution now so bad hosts/ports don't slip through
            // to a TcpListener::bind() failure minutes into startup.
            std::net::ToSocketAddrs::to_socket_addrs(&bind.as_str())
                .with_context(|| format!("resolve HTTP bind address {bind}"))?
                .next()
                .with_context(|| format!("resolve HTTP bind address {bind}: no addresses"))?;
            Ok(TransportConfig::Http { bind })
        }
        other => Err(anyhow!(
            "unknown THEMIS_TRANSPORT: {other} (expected `stdio` or `http`)"
        )),
    }
}

/// Read an optional env var, treating empty strings as unset. Some
/// orchestrators (`docker -e VAR` with no value, some CI runners) inject
/// empty strings for undefined variables — `env::var` alone can't
/// distinguish those from a real empty value, so we collapse both.
fn env_string(var: &str) -> Option<String> {
    std::env::var(var).ok().filter(|s| !s.is_empty())
}

/// Like [`env_string`] but with a hard-coded fallback for the common
/// "optional with a default" pattern.
fn env_or(var: &str, default: &str) -> String {
    env_string(var).unwrap_or_else(|| default.to_string())
}

/// Refreshes run on a `tokio::time::sleep(ttl)` loop — a zero TTL would tight-
/// spin against the backend. Clamp to at least one second.
const MIN_CACHE_TTL_SECS: u64 = 1;

/// Parse a u64-seconds duration env var, falling back to `default_secs` if
/// unset or unparseable. Always clamps to at least [`MIN_CACHE_TTL_SECS`] so
/// the refresher cannot tight-spin.
fn env_duration(var: &str, default_secs: u64) -> Duration {
    let secs = std::env::var(var)
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(default_secs)
        .max(MIN_CACHE_TTL_SECS);
    Duration::from_secs(secs)
}

/// Lazily-initialised handle to the shared content [`Source`]. Set once by
/// [`init`]; every read goes through [`source()`].
static SOURCE: OnceLock<Arc<Source>> = OnceLock::new();
/// Lazily-initialised Python site-packages path. Set once by [`init`]; read
/// via [`python_site()`].
static PYTHON_SITE: OnceLock<PathBuf> = OnceLock::new();

/// Build the initial content snapshot and spawn the background refresher.
/// Returns `Err` if the first load fails so `main` can propagate a non-zero
/// exit code; subsequent refresh failures are logged but do not crash.
pub async fn init(cfg: InitConfig) -> Result<()> {
    PYTHON_SITE
        .set(cfg.python_site)
        .map_err(|_| anyhow!("config::init called twice"))?;
    let backend = cfg.source.build_backend()?;
    let source = Source::init(backend).await?;
    source.spawn_refresher(cfg.cache_ttl);
    SOURCE
        .set(source)
        .map_err(|_| anyhow!("config::init called twice"))?;
    Ok(())
}

/// Access the shared content [`Source`]. Panics if [`init`] has not run —
/// every caller in production goes through `main`, which initialises before
/// serving the first request.
pub fn source() -> &'static Source {
    SOURCE
        .get()
        .expect("source not initialised — call config::init first")
        .as_ref()
}

/// Path to the directory the embedded Python interpreter should add to its
/// `site` (must contain `themis_tools` + its PyPI deps). Panics if [`init`]
/// has not run.
pub fn python_site() -> &'static Path {
    PYTHON_SITE
        .get()
        .expect("python_site not initialised — call config::init first")
        .as_path()
}
