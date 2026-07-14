//! End-to-end test of the MCP stdio protocol.
//!
//! Spawns the compiled binary, speaks JSON-RPC over its stdin/stdout, and
//! asserts each tool responds correctly.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

/// Use cargo's own knowledge of which binary belongs to this test crate.
/// `CARGO_BIN_EXE_<bin>` is set by cargo when building integration tests and
/// always points at the binary built for the current profile.
fn binary_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_themis-lake"))
}

fn fixtures() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let wiki = dir.path().join("wiki");
    let standards = wiki.join("standards");
    std::fs::create_dir_all(&standards).unwrap();
    std::fs::write(wiki.join("index.md"), "# Wiki Index\n").unwrap();
    std::fs::write(
        standards.join("index.md"),
        "# Standards Index\nTopics include data_modeling.md\n",
    )
    .unwrap();
    std::fs::write(standards.join("data_modeling.md"), "# Data Modeling\nhello").unwrap();
    dir
}

struct Session {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stderr: ChildStderr,
    next_id: u64,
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

impl Session {
    async fn spawn(root: &std::path::Path) -> Self {
        let mut child = Command::new(binary_path())
            .env("THEMIS_SOURCE", "local")
            .env("THEMIS_LOCAL_ROOT", root)
            .env("THEMIS_PYTHON_SITE", local_python_site())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Reap the child as soon as the Session is dropped — `Drop`
            // can't `.await` and `start_kill` only sends the signal, so
            // without `kill_on_drop` a panicking test leaves the binary
            // running until the OS finally collects it.
            .kill_on_drop(true)
            .spawn()
            .expect("spawn themis-lake");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let stderr = child.stderr.take().unwrap();
        Self {
            child,
            stdin,
            stdout,
            stderr,
            next_id: 1,
        }
    }

    /// Drain whatever the server has written to stderr so far. We kill the
    /// child first because `read_to_end` waits for EOF on the pipe — if the
    /// child is still running (the common case when we drain from the
    /// timeout branch), the read would block forever and mask the original
    /// panic. Bound the drain in a short timeout as belt-and-braces in case
    /// the OS hasn't propagated the kill yet.
    async fn drain_stderr(&mut self) -> String {
        let _ = self.child.start_kill();
        let mut buf = Vec::new();
        let _ = timeout(
            Duration::from_secs(2),
            self.stderr.read_to_end(&mut buf),
        )
        .await;
        String::from_utf8_lossy(&buf).into_owned()
    }

    async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let req = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let line = format!("{req}\n");
        self.stdin.write_all(line.as_bytes()).await.unwrap();
        self.stdin.flush().await.unwrap();
        loop {
            let mut buf = String::new();
            match timeout(Duration::from_secs(10), self.stdout.read_line(&mut buf)).await {
                Ok(Ok(0)) => {
                    let stderr = self.drain_stderr().await;
                    panic!("server closed stdout (stderr was: {stderr})");
                }
                Ok(Ok(_)) => {}
                Ok(Err(e)) => {
                    let stderr = self.drain_stderr().await;
                    panic!("read line failed: {e} (stderr was: {stderr})");
                }
                Err(_) => {
                    let stderr = self.drain_stderr().await;
                    panic!("response timeout (stderr was: {stderr})");
                }
            }
            let v: Value = serde_json::from_str(&buf).expect("valid json");
            if v.get("id") == Some(&json!(id)) {
                return v;
            }
            // ignore notifications/responses to other ids
        }
    }

    async fn notify(&mut self, method: &str) {
        let req = json!({ "jsonrpc": "2.0", "method": method });
        let line = format!("{req}\n");
        self.stdin.write_all(line.as_bytes()).await.unwrap();
        self.stdin.flush().await.unwrap();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

async fn initialized(root: &std::path::Path) -> Session {
    let mut s = Session::spawn(root).await;
    let init = s
        .call(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "0" },
            }),
        )
        .await;
    assert!(init.get("result").is_some(), "initialize failed: {init}");
    s.notify("notifications/initialized").await;
    s
}

fn tool_text(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("expected text content, got: {response}"))
}

#[tokio::test]
async fn lists_expected_tools() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s.call("tools/list", json!({})).await;
    let names: Vec<&str> = resp["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"answer_from_wiki"),
        "missing answer_from_wiki: {names:?}"
    );
    assert!(
        names.contains(&"hello_world_with_python"),
        "missing hello_world_with_python: {names:?}"
    );
}

#[tokio::test]
async fn answer_from_wiki_no_args_returns_root_index() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s
        .call(
            "tools/call",
            json!({ "name": "answer_from_wiki", "arguments": {} }),
        )
        .await;
    let text = tool_text(&resp);
    assert!(text.contains("# Wiki Index"), "got: {text}");
}

#[tokio::test]
async fn answer_from_wiki_returns_section_index() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s
        .call(
            "tools/call",
            json!({
                "name": "answer_from_wiki",
                "arguments": { "paths": ["standards/index"] },
            }),
        )
        .await;
    let text = tool_text(&resp);
    assert!(text.contains("# Standards Index"), "got: {text}");
    assert!(text.contains("standards/index"), "got: {text}");
}

#[tokio::test]
async fn answer_from_wiki_returns_topic_file() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s
        .call(
            "tools/call",
            json!({
                "name": "answer_from_wiki",
                "arguments": { "paths": ["standards/data_modeling"] },
            }),
        )
        .await;
    let text = tool_text(&resp);
    assert!(text.contains("Data Modeling"), "got: {text}");
}

/// Backwards compatibility: clients (and the LLM, drawing on training data)
/// may still pass a `.md` suffix or mixed case. Canonicalization on the
/// way in must accept both forms.
#[tokio::test]
async fn answer_from_wiki_accepts_legacy_md_suffix_and_mixed_case() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s
        .call(
            "tools/call",
            json!({
                "name": "answer_from_wiki",
                "arguments": { "paths": ["Standards/Data_Modeling.MD"] },
            }),
        )
        .await;
    let text = tool_text(&resp);
    assert!(text.contains("Data Modeling"), "got: {text}");
}

#[tokio::test]
async fn answer_from_wiki_rejects_path_traversal() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s
        .call(
            "tools/call",
            json!({
                "name": "answer_from_wiki",
                "arguments": { "paths": ["../escape.md"] },
            }),
        )
        .await;
    let text = tool_text(&resp);
    assert!(text.contains("must be relative"), "got: {text}");
}

/// Mixed-case raw paths must canonicalize to lowercase canonical keys so
/// the URI is stable regardless of how authors capitalize their files,
/// and the lowercase URI round-trips through `resources/read`.
#[tokio::test]
async fn mixed_case_files_canonicalize_to_lowercase_uri() {
    let fx = fixtures();
    let nested = fx.path().join("wiki").join("Mixed");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("CaseFile.MD"), "# Mixed Case File\n").unwrap();
    let mut s = initialized(fx.path()).await;

    let list = s.call("resources/list", json!({})).await;
    let uris: Vec<String> = list["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["uri"].as_str().unwrap().to_string())
        .collect();
    assert!(
        uris.contains(&"themis://wiki/mixed/casefile".to_string()),
        "expected lowercase URI, got: {uris:?}"
    );

    let read = s
        .call(
            "resources/read",
            json!({ "uri": "themis://wiki/mixed/casefile" }),
        )
        .await;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("Mixed Case File"), "got: {text}");
}

#[tokio::test]
async fn lists_and_reads_wiki_resources() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let list = s.call("resources/list", json!({})).await;
    let resources = list["result"]["resources"].as_array().unwrap();
    let uris: Vec<&str> = resources
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();
    assert!(
        uris.contains(&"themis://wiki/standards/data_modeling"),
        "got: {uris:?}"
    );

    let read = s
        .call(
            "resources/read",
            json!({ "uri": "themis://wiki/standards/data_modeling" }),
        )
        .await;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("Data Modeling"), "got: {text}");
}

#[tokio::test]
async fn resources_carry_provenance_meta_and_annotations() {
    let fx = git_fixtures();
    let mut s = initialized(fx.path()).await;

    let list = s.call("resources/list", json!({})).await;
    let entry = list["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["uri"] == "themis://wiki/standards/data_modeling")
        .expect("resource present");
    let sha = entry["_meta"]["commitSha"].as_str().expect("commitSha set");
    assert_eq!(sha.len(), 40, "expected full SHA, got {sha}");
    assert_eq!(entry["_meta"]["source"], "local");
    assert!(
        entry["annotations"]["lastModified"].is_string(),
        "missing annotations.lastModified: {entry}"
    );

    let read = s
        .call(
            "resources/read",
            json!({ "uri": "themis://wiki/standards/data_modeling" }),
        )
        .await;
    let body = &read["result"]["contents"][0];
    assert_eq!(body["_meta"]["commitSha"].as_str().unwrap(), sha);
    assert_eq!(body["_meta"]["source"], "local");
    assert!(body["_meta"]["lastModified"].is_string());
}

/// Same content as `fixtures()` but the tempdir is initialised as a git
/// repo with one commit so the LocalBackend can report a real HEAD SHA and
/// commit timestamp. Skip the test when `git` is unavailable.
fn git_fixtures() -> TempDir {
    let dir = fixtures();
    let run = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status();
        match status {
            Ok(s) if s.success() => (),
            _ => panic!("git {args:?} failed; install git to run this test"),
        }
    };
    run(&["init", "-q"]);
    run(&["config", "user.email", "test@example.com"]);
    run(&["config", "user.name", "test"]);
    run(&["config", "commit.gpgsign", "false"]);
    run(&["add", "-A"]);
    run(&["commit", "-q", "-m", "fixture"]);
    dir
}

#[tokio::test]
async fn calls_hello_world_with_python() {
    let fx = fixtures();
    let mut s = initialized(fx.path()).await;
    let resp = s
        .call(
            "tools/call",
            json!({
                "name": "hello_world_with_python",
                "arguments": { "name": "Themis" },
            }),
        )
        .await;
    let text = tool_text(&resp);
    assert!(text.contains("Hello, Themis, from Python!"), "got: {text}");
    assert!(text.contains("(oo)"), "expected cowsay art, got: {text}");
}
