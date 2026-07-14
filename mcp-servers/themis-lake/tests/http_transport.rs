//! End-to-end test of the streamable-HTTP transport.
//!
//! Spawns the compiled binary with `THEMIS_TRANSPORT=http` bound to a
//! kernel-assigned port on `127.0.0.1`, drives an
//! initialize → notifications/initialized → tools/list handshake over
//! HTTP, and asserts `answer_from_wiki` appears in the response.
//!
//! Kept separate from the stdio integration suite so failures point at
//! the right transport, and to avoid pulling an HTTP client into the
//! stdio path.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep};

const HOST: &str = "127.0.0.1";

fn binary_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_themis-lake"))
}

fn fixtures() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let wiki = dir.path().join("wiki");
    std::fs::create_dir_all(&wiki).unwrap();
    std::fs::write(wiki.join("index.md"), "# Wiki Index\n").unwrap();
    dir
}

fn local_python_site() -> PathBuf {
    let venv = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("python")
        .join(".venv")
        .join("lib");
    let py_dir = std::fs::read_dir(&venv)
        .expect("python/.venv missing — run `uv sync` in mcp-servers/themis-lake/python")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("python"))
        })
        .expect("no pythonX.Y dir under .venv/lib");
    py_dir.join("site-packages")
}

/// Wraps the spawned child so `Drop` reliably kills it — a panic in the
/// test body would otherwise leave the server running on the bound port
/// past the test process.
struct Server {
    child: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

/// Spawn the server bound to `port`. stderr is inherited so its logs
/// surface in the test output on failure; nothing parses it, so there's
/// no pipe to keep drained. Readiness is confirmed separately by
/// `wait_until_listening`.
async fn spawn(port: u16, root: &Path) -> Server {
    let child = Command::new(binary_path())
        .env("THEMIS_TRANSPORT", "http")
        .env("THEMIS_HTTP_HOST", HOST)
        .env("THEMIS_HTTP_PORT", port.to_string())
        .env("THEMIS_SOURCE", "local")
        .env("THEMIS_LOCAL_ROOT", root)
        .env("THEMIS_PYTHON_SITE", local_python_site())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn themis-lake");
    Server { child }
}

/// Grab a free ephemeral port by binding then immediately dropping the
/// listener; the server re-binds it on startup. The bind/re-bind race is
/// harmless because `wait_until_listening` blocks until the server's own
/// socket is actually accepting.
fn reserve_port() -> u16 {
    std::net::TcpListener::bind((HOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Poll the port until the server accepts a TCP connection or the
/// deadline passes. This ties readiness to the thing the test actually
/// needs — the socket being up — instead of scraping a log line and
/// guessing with a fixed sleep.
async fn wait_until_listening(port: u16) {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if TcpStream::connect(addr).await.is_ok() {
            return;
        }
        sleep(Duration::from_millis(50)).await;
    }
    panic!("server never started listening on {addr}");
}

/// POST a JSON-RPC message to `/mcp` with the headers every MCP
/// streamable-HTTP request needs, optionally carrying a session id.
async fn rpc(
    client: &reqwest::Client,
    base: &str,
    session: Option<&str>,
    body: Value,
) -> reqwest::Response {
    let mut req = client
        .post(base)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body(body.to_string());
    if let Some(id) = session {
        req = req.header("mcp-session-id", id);
    }
    req.send().await.expect("request send failed")
}

#[tokio::test]
async fn http_transport_lists_tools() {
    let root = fixtures();
    let port = reserve_port();
    let _server = spawn(port, root.path()).await;
    wait_until_listening(port).await;

    let base = format!("http://{HOST}:{port}/mcp");
    let client = reqwest::Client::new();

    // initialize — the server assigns a session id in the response header.
    let resp = rpc(
        &client,
        &base,
        None,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "http-integration", "version": "0"}
            }
        }),
    )
    .await;
    assert!(
        resp.status().is_success(),
        "initialize returned {}",
        resp.status()
    );
    let session = resp
        .headers()
        .get("mcp-session-id")
        .expect("no Mcp-Session-Id header")
        .to_str()
        .unwrap()
        .to_string();

    // Complete the handshake.
    rpc(
        &client,
        &base,
        Some(&session),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )
    .await;

    // tools/list must advertise answer_from_wiki.
    let body = rpc(
        &client,
        &base,
        Some(&session),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    )
    .await
    .text()
    .await
    .expect("tools/list body read");
    assert!(
        body.contains("\"answer_from_wiki\""),
        "tools/list did not advertise answer_from_wiki: {body}"
    );
}
