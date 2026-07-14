//! `answer_from_wiki` — single-tool entry point into the Themis Lake wiki.
//!
//! Three call patterns, all driven by the optional `paths` argument:
//!
//! 1. **Discover root** — call with no arguments. Returns `index` at the
//!    wiki root so the model can identify which sections exist.
//! 2. **Drill into sections** — pass `["<section>/index", ...]`. Returns
//!    each section's index so the model can see the topic list for those
//!    sections.
//! 3. **Read topics** — pass `["<section>/<topic>", ...]`. Returns the
//!    full content of each topic file.
//!
//! Paths are canonical (lowercase, no `.md` extension). The tool also
//! accepts `.md`-suffixed and mixed-case paths because [`canonical_key`]
//! strips and lowercases them on the way in. All reads hit the in-memory
//! snapshot — no IO, no async, no fallibility at request time. Paths are
//! sanitised against traversal before lookup.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, schemars};
use serde::Deserialize;

use crate::config;
use crate::source::{Snapshot, canonical_key};

#[derive(Debug, Deserialize, schemars::JsonSchema, Default)]
pub struct AnswerFromWikiParams {
    /// Optional list of wiki paths relative to the wiki root.
    ///
    /// - Omit or pass `[]` to receive the root `index` (use this first to
    ///   discover which sections exist).
    /// - Pass section indexes like `["standards/index", "roles/index"]` to
    ///   learn which topics each section contains.
    /// - Pass topic paths like `["standards/data_modeling",
    ///   "roles/data-engineer"]` to read full content.
    ///
    /// Paths are canonical: lowercase, with no `.md` extension. A trailing
    /// `.md` and mixed-case inputs are accepted for backwards compatibility
    /// but the canonical form is preferred. Paths must stay inside the
    /// wiki — `..` and absolute paths are rejected.
    #[serde(default)]
    pub paths: Vec<String>,
}

/// Entry point invoked from `main`'s tool router. Empty `paths` returns
/// the root index; non-empty `paths` renders each requested file (with a
/// per-file error inline if a path is unreadable, so one bad path doesn't
/// drop the whole response).
pub fn call(params: Parameters<AnswerFromWikiParams>) -> CallToolResult {
    let Parameters(AnswerFromWikiParams { paths }) = params;
    let snap = config::source().snapshot();
    let text = if paths.is_empty() {
        read_root_index(&snap)
    } else {
        render_paths(&snap, &paths)
    };
    CallToolResult::success(vec![rmcp::model::Content::text(text)])
}

/// Return the wiki's root `index`, or a fallback string if the file is
/// missing from the snapshot. The fallback is fed to the model verbatim, so
/// it must read like a plain answer.
fn read_root_index(snap: &Snapshot) -> String {
    let key = canonical_key(&format!("{}/index", config::WIKI_PREFIX));
    let mut out = String::new();
    match snap.read(&key) {
        Some(body) => out.push_str(&body),
        None => out.push_str("No wiki index found."),
    }
    out
}

/// Stitch every requested file into one response, separated by `---`. A
/// per-path error is rendered inline (`ERROR: ...`) so a single bad path
/// doesn't abort the whole call — the model can still use the rest.
fn render_paths(snap: &Snapshot, paths: &[String]) -> String {
    let mut out = String::new();
    for path in paths {
        out.push_str(&format!("# {path}\n\n"));
        match read_one(snap, path) {
            Ok(content) => out.push_str(content.trim_end()),
            Err(e) => out.push_str(&format!("ERROR: {e}")),
        }
        out.push_str("\n\n---\n\n");
    }
    out
}

/// Read one wiki file by relative path. Enforces path safety (must be
/// relative, no `..`, no absolute root) before touching the snapshot so
/// traversal attempts fail before the lookup. The input is canonicalized
/// (lowercase, strip trailing `.md`) so callers can pass any form.
fn read_one(snap: &Snapshot, path: &str) -> Result<Arc<str>, String> {
    let safe = sanitize_relative(path)
        .ok_or_else(|| format!("path must be relative and stay inside the wiki: {path}"))?;
    let key = canonical_key(&format!(
        "{}/{}",
        config::WIKI_PREFIX,
        safe.to_string_lossy().replace('\\', "/")
    ));
    snap.read(&key).ok_or_else(|| format!("not found: {path}"))
}

/// Accept a relative path with only `Normal` components — no `..`, no
/// absolute root, no current-dir markers, no Windows prefixes.
fn sanitize_relative(rel: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(part) => out.push(part),
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `..` components must be rejected — they're the obvious path-
    /// traversal vector and would let a caller read outside `wiki/`.
    #[test]
    fn sanitize_rejects_parent_traversal() {
        assert!(sanitize_relative("../escape.md").is_none());
    }

    /// Absolute paths must be rejected so a caller can't bypass the wiki
    /// prefix entirely.
    #[test]
    fn sanitize_rejects_absolute() {
        assert!(sanitize_relative("/etc/passwd").is_none());
    }

    /// The happy path: a plain `<section>/<topic>` round-trips through
    /// the sanitiser unchanged.
    #[test]
    fn sanitize_accepts_nested_relative() {
        let p = sanitize_relative("standards/data_modeling").unwrap();
        assert_eq!(p, PathBuf::from("standards/data_modeling"));
    }
}
