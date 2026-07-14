//! Read-only access to the wiki content.
//!
//! At startup, the configured `Backend` (GitHub or filesystem) loads every
//! `wiki/**.md` into one immutable [`Snapshot`]. That snapshot lives behind
//! an [`ArcSwap`] — the read path is a lock-free atomic load, never blocks,
//! never fails, and never does IO.
//!
//! A background task refreshes the snapshot every `ttl` seconds. If a
//! refresh fails (network blip, GitHub rate limit), we log and keep serving
//! the previous snapshot — the user-facing experience stays smooth and the
//! next tick retries. The refresher holds a `Weak<Source>` so it exits if
//! the `Source` itself is dropped.
//!
//! ## Canonical keys
//!
//! Every key inside a [`Snapshot`] is canonical: ASCII-lowercase with the
//! trailing `.md` extension stripped. `wiki/Standards/Data_Modeling.md`
//! becomes `wiki/standards/data_modeling`. Callers normalize their inputs
//! through [`canonical_key`] before lookup, so the snapshot itself never
//! needs parallel-lowercase fields or case-insensitive matchers.
//!
//! File contents are stored as `Arc<str>` so `read()` returns a cheap handle
//! clone (one atomic-inc) instead of memcpy-ing the entire body.

pub mod github;
pub mod local;

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
use std::time::Duration;

use anyhow::Result;
use arc_swap::ArcSwap;
use chrono::{DateTime, Utc};

pub use github::GitHubBackend;
pub use local::LocalBackend;

/// Polymorphic content backend. An enum (rather than a `Box<dyn Trait>`)
/// keeps the set of backends closed and visible from one place — there
/// will only ever be a small fixed number of them, so the flexibility of
/// trait objects buys nothing here.
pub enum Backend {
    GitHub(GitHubBackend),
    Local(LocalBackend),
}

impl Backend {
    /// Build a fresh [`Snapshot`] by dispatching to the underlying backend.
    /// Called once at startup and on every refresh tick — both sites tolerate
    /// failure (the refresher logs and keeps the previous snapshot).
    async fn load_snapshot(&self) -> Result<Snapshot> {
        match self {
            Backend::GitHub(g) => g.load_snapshot().await,
            Backend::Local(l) => l.load_snapshot().await,
        }
    }
}

/// Which backend produced a [`Snapshot`]. Surfaced to MCP clients via the
/// `_meta` slot on resources and content so they can tell which deployment
/// they are talking to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    GitHub,
    Local,
}

impl SourceKind {
    /// Stable string label for the `_meta.source` field on MCP resources and
    /// content. Lower-case, matches the values accepted by `THEMIS_SOURCE`.
    pub fn as_str(self) -> &'static str {
        match self {
            SourceKind::GitHub => "github",
            SourceKind::Local => "local",
        }
    }
}

/// Provenance metadata attached to every resource in a [`Snapshot`].
///
/// `commit_sha` and `last_modified` are populated when the backend can
/// resolve them (always for GitHub, best-effort for Local via `git`).
/// `branch` is `None` for Local because a working tree may be detached or
/// dirty — what's on disk isn't necessarily what's on any branch.
#[derive(Debug, Clone)]
pub struct SnapshotProvenance {
    pub source: SourceKind,
    pub branch: Option<String>,
    pub commit_sha: Option<String>,
    pub last_modified: Option<DateTime<Utc>>,
}

/// Immutable point-in-time view of the wiki content. Backends produce one per
/// refresh; the request path only ever reads them, never mutates. Stored in a
/// `BTreeMap` so [`Snapshot::list_prefix`] can walk a path prefix in
/// O(log n + k) without scanning every file.
pub struct Snapshot {
    files: BTreeMap<String, Arc<str>>,
    provenance: SnapshotProvenance,
}

impl Snapshot {
    /// Build a snapshot from a raw `path -> body` map. Normalizes every key
    /// through [`canonical_key`] (lowercase, no `.md`) so the read path
    /// can do an exact `BTreeMap::get` without re-doing the same dance.
    /// Two raw paths that normalize to the same key collide; the first one
    /// wins and the rest are logged + dropped.
    pub(crate) fn build(files: BTreeMap<String, String>, provenance: SnapshotProvenance) -> Self {
        let mut canon: BTreeMap<String, Arc<str>> = BTreeMap::new();
        for (path, body) in files {
            let key = canonical_key(&path);
            if canon.contains_key(&key) {
                tracing::warn!(
                    "duplicate canonical key {key:?} (from {path:?}) — keeping the first occurrence"
                );
                continue;
            }
            canon.insert(key, Arc::<str>::from(body));
        }
        Self {
            files: canon,
            provenance,
        }
    }
}

/// The runtime view of one configured content backend. Owns the backend
/// (used by the refresher) and an [`ArcSwap`] holding the current snapshot
/// (read by every request).
pub struct Source {
    backend: Backend,
    snapshot: ArcSwap<Snapshot>,
}

impl Source {
    /// Build the initial snapshot synchronously. Fails fast if the backend
    /// can't load (bad token, wrong branch, network down) — caller is
    /// expected to propagate so the process exits non-zero.
    pub async fn init(backend: Backend) -> Result<Arc<Self>> {
        let initial = backend.load_snapshot().await?;
        Ok(Arc::new(Self {
            backend,
            snapshot: ArcSwap::from_pointee(initial),
        }))
    }

    /// Spawn a refresher that rebuilds the snapshot every `ttl` and atomically
    /// swaps it in. Uses `Weak` so the task self-terminates when the `Source`
    /// is dropped.
    pub fn spawn_refresher(self: &Arc<Self>, ttl: Duration) {
        let weak = Arc::downgrade(self);
        tokio::spawn(refresh_loop(weak, ttl));
    }

    /// Acquire the current snapshot. Every reader path that needs more than
    /// one piece of information (e.g. listing + provenance) must hold this
    /// guard for the whole observation so the refresher cannot swap a new
    /// snapshot in mid-call.
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snapshot.load_full()
    }
}

impl Snapshot {
    /// Canonical keys under `prefix`, in path order. The prefix is normalized
    /// the same way snapshot keys are, so callers can pass `"wiki"` or
    /// `"Wiki/"` interchangeably.
    pub fn list_prefix(&self, prefix: &str) -> Vec<String> {
        let needle = canonical_prefix(prefix);
        self.files
            .range::<String, _>(needle.clone()..)
            .take_while(|(k, _)| k.starts_with(&needle))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Read a file by canonical key. Returns `None` if the key isn't in the
    /// snapshot. The returned `Arc<str>` is a cheap clone of the body — no
    /// memcpy.
    pub fn read(&self, key: &str) -> Option<Arc<str>> {
        self.files.get(key).cloned()
    }

    /// Provenance for the snapshot. Stable for its lifetime.
    pub fn provenance(&self) -> &SnapshotProvenance {
        &self.provenance
    }

}

/// Long-running task spawned by [`Source::spawn_refresher`]. Sleeps `ttl`
/// between rebuilds and self-terminates when the owning `Source` is dropped
/// (the `Weak::upgrade` returns `None`). A failed load logs and keeps the
/// previous snapshot — the user-facing path never sees a hole.
async fn refresh_loop(weak: Weak<Source>, ttl: Duration) {
    loop {
        tokio::time::sleep(ttl).await;
        let Some(source) = weak.upgrade() else { return };
        match source.backend.load_snapshot().await {
            Ok(snap) => {
                source.snapshot.store(Arc::new(snap));
                tracing::debug!("content snapshot refreshed");
            }
            Err(e) => {
                tracing::warn!("snapshot refresh failed (keeping previous): {e:#}");
            }
        }
    }
}

/// Canonicalize a path for snapshot keying: ASCII-lowercase, strip one
/// trailing `.md` if present. Backends call this before insertion; lookup
/// callers call it on every user-supplied path before `Snapshot::read`.
///
/// Idempotent — `canonical_key(canonical_key(p)) == canonical_key(p)`.
pub fn canonical_key(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    match lower.strip_suffix(".md") {
        Some(stem) => stem.to_string(),
        None => lower,
    }
}

/// Canonicalize a prefix string for [`Snapshot::list_prefix`]: lowercases
/// and ensures exactly one trailing `/` when non-empty so a prefix scan of
/// `"wiki"` doesn't accidentally include `wiki_archive/...`. Empty input
/// returns empty (walk everything).
fn canonical_prefix(prefix: &str) -> String {
    let trimmed = prefix.trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    let mut out = trimmed.to_ascii_lowercase();
    out.push('/');
    out
}

/// Single rule for which repo paths a backend should ingest. Wiki markdown
/// only — everything else would waste memory and (for GitHub) API calls.
/// Operates on the raw path before canonicalization because backends apply
/// this filter when listing the underlying source.
pub(crate) fn is_relevant(path: &str) -> bool {
    if let Some(rest) = path.strip_prefix("wiki/") {
        return rest.to_ascii_lowercase().ends_with(".md");
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_key_lowercases_and_strips_md() {
        assert_eq!(canonical_key("wiki/Standards/Data_Modeling.md"), "wiki/standards/data_modeling");
        assert_eq!(canonical_key("wiki/INDEX.MD"), "wiki/index");
        assert_eq!(canonical_key("skills/Greet/SKILL.md"), "skills/greet/skill");
    }

    /// Paths without a `.md` extension are still canonicalized (lowercased)
    /// so callers can pass either form interchangeably.
    #[test]
    fn canonical_key_no_extension_still_lowercases() {
        assert_eq!(canonical_key("wiki/standards/data_modeling"), "wiki/standards/data_modeling");
        assert_eq!(canonical_key("Wiki/INDEX"), "wiki/index");
    }

    /// Idempotence — running `canonical_key` on its own output must produce
    /// the same key. Critical because both backends and lookups call it.
    #[test]
    fn canonical_key_is_idempotent() {
        let once = canonical_key("wiki/STAND.MD");
        let twice = canonical_key(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn canonical_prefix_handles_empty_and_trailing_slash() {
        assert_eq!(canonical_prefix(""), "");
        assert_eq!(canonical_prefix("/"), "");
        assert_eq!(canonical_prefix("wiki"), "wiki/");
        assert_eq!(canonical_prefix("wiki/"), "wiki/");
        assert_eq!(canonical_prefix("Wiki"), "wiki/");
    }
}
