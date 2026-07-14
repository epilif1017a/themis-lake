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

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep};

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

/// Spawn the server and block until it logs "streamable-http transport
/// listening" on stderr, then return the handle. The caller supplies the
/// port (picked ahead of time from a bound-then-dropped listener) so the
/// bind address is deterministic without parsing the log line.
async fn spawn(port: u16, root: &std::path::Path) -> Server {
    let mut child = Command::new(binary_path())
        .env("THEMIS_TRANSPORT", "http")
        .env("THEMIS_HTTP_HOST", "127.0.0.1")
        .env("THEMIS_HTTP_PORT", port.to_string())
        .env("THEMIS_SOURCE", "local")
        .env("THEMIS_LOCAL_ROOT", root)
        .env("THEMIS_PYTHON_SITE", local_python_site())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn themis-lake");
    let stderr = child.stderr.take().unwrap();
    let mut reader = BufReader::new(stderr).lines();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if Instant::now() >= deadline {
            panic!("server never announced streamable-http readiness");
        }
        let line = tokio::time::timeout(Duration::from_secs(5), reader.next_line())
            .await
            .expect("stderr read timed out")
            .expect("stderr read failed");
        match line {
            Some(l) if l.contains("streamable-http transport listening") => break,
            Some(_) => continue,
            None => panic!("server exited before announcing readiness"),
        }
    }
    Server { child }
}

#[tokio::test]
async fn http_transport_lists_tools() {
    let root = fixtures();
    // Reserve an ephemeral port by binding+dropping — the server then
    // takes it on its own bind() call. Race window is tiny in practice.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let _server = spawn(port, root.path()).await;
    // Small grace window between the log line and the socket accepting.
    sleep(Duration::from_millis(100)).await;

    let base = format!("http://127.0.0.1:{port}/mcp");
    let client = reqwest::Client::new();

    let init = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "http-integration", "version": "0"}
        }
    });
    let resp = client
        .post(&base)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body(init.to_string())
        .send()
        .await
        .expect("initialize send failed");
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

    client
        .post(&base)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-session-id", &session)
        .body(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string())
        .send()
        .await
        .expect("initialized notification send failed");

    let body = client
        .post(&base)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-session-id", &session)
        .body(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}).to_string())
        .send()
        .await
        .expect("tools/list send failed")
        .text()
        .await
        .expect("tools/list body read");
    assert!(
        body.contains("\"answer_from_wiki\""),
        "tools/list did not advertise answer_from_wiki: {body}"
    );
}
