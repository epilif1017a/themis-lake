//! Filesystem backend for [`crate::source::Source`] — used in tests and for
//! local dev so the server doesn't need a `THEMIS_GIT_TOKEN` to run against a
//! checked-out tree.
//!
//! Walks `wiki/` once at snapshot-build time, loading every relevant file
//! into memory. Skills, agents, and instructions are the CLI's problem —
//! they're installed into AI-client config dirs by `themis install`, not
//! served at runtime. Symlinks are skipped so a misplaced
//! `wiki/escape -> /` cannot exfiltrate files. Paths that escape the root
//! are also rejected at walk time via the prefix-strip check.
//!
//! All synchronous IO (filesystem walk, `git` subprocess) runs inside
//! `tokio::task::spawn_blocking` so we never park a tokio worker thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};

use super::{Snapshot, SnapshotProvenance, SourceKind};

/// Filesystem-backed backend rooted at a single directory. Used in tests
/// and `THEMIS_SOURCE=local` deployments so a `THEMIS_GIT_TOKEN` isn't needed
/// to run against an on-disk checkout.
pub struct LocalBackend {
    root: PathBuf,
}

impl LocalBackend {
    /// Wrap a root path. No IO happens here — the directory is only walked
    /// when [`Self::load_snapshot`] is called.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Walk `root/wiki`, load every relevant file, and attach best-effort
    /// git provenance (HEAD SHA + committer date). All synchronous IO runs
    /// under `spawn_blocking` so we never park a tokio worker on a slow
    /// filesystem or a hung `git` process.
    pub async fn load_snapshot(&self) -> Result<Snapshot> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || load_snapshot_blocking(&root))
            .await
            .context("local snapshot load task join")?
    }
}

fn load_snapshot_blocking(root: &Path) -> Result<Snapshot> {
    let mut files = BTreeMap::new();
    walk(root, &root.join("wiki"), &mut files);
    let provenance = SnapshotProvenance {
        source: SourceKind::Local,
        // A working tree may be detached or dirty, so we don't claim a
        // branch even if `git symbolic-ref` could give us one. Callers
        // who care can read the SHA.
        branch: None,
        commit_sha: git_head_sha(root),
        last_modified: git_head_date(root),
    };
    Ok(Snapshot::build(files, provenance))
}

/// `git rev-parse HEAD` — `None` if git is missing or the root isn't a repo.
fn git_head_sha(root: &Path) -> Option<String> {
    run_git(root, &["rev-parse", "HEAD"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Commit date of HEAD in RFC 3339. `None` on any error (not in a repo, git
/// missing, parse failure).
fn git_head_date(root: &Path) -> Option<DateTime<Utc>> {
    let raw = run_git(root, &["log", "-1", "--format=%cI", "HEAD"])?;
    DateTime::parse_from_rfc3339(raw.trim())
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

/// Run `git -C <root> <args...>` and return stdout as a `String`. Returns
/// `None` if git isn't on `PATH`, the exit status is non-zero, or stdout
/// isn't valid UTF-8 — every caller treats absence as "no provenance".
/// Already inside a blocking task, so the synchronous `Command::output()`
/// is fine here.
fn run_git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// Depth-first walk of `dir`, inserting every file whose path-relative-to-
/// `root` passes [`super::is_relevant`] into `out`. Symlinks are skipped
/// outright so a misplaced `wiki/escape -> /` can't exfiltrate files. Read
/// failures are logged and skipped — one unreadable file shouldn't break
/// the whole snapshot.
fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            tracing::warn!("skipping symlink: {:?}", entry.path());
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            walk(root, &path, out);
        } else if ft.is_file() {
            let Ok(rel) = path.strip_prefix(root) else { continue };
            let key = rel.to_string_lossy().replace('\\', "/");
            if !super::is_relevant(&key) {
                continue;
            }
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    out.insert(key, content);
                }
                Err(e) => {
                    tracing::warn!("failed to read {path:?}: {e}");
                }
            }
        }
    }
}
