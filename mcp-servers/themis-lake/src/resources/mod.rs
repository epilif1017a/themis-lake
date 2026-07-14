//! Wiki resources loaded from the in-memory content snapshot.
//!
//! `list` enumerates every wiki entry as a
//! `themis://wiki/<canonical key without the wiki/ prefix>` resource.
//! `read` returns the contents of one such resource.
//!
//! Snapshot keys are already canonical (ASCII-lowercase, no `.md`
//! extension), so the URI tail IS the key minus the leading `wiki/` —
//! no per-call extension stripping or case-insensitive fallbacks.
//!
//! Both surfaces carry snapshot provenance:
//!   - `annotations.lastModified` — the commit timestamp of the snapshot.
//!   - `_meta` — `{ commitSha, branch, source }` so clients can pin work
//!     to a specific revision and surface "you're looking at commit
//!     abcd1234" in their UI.
//!
//! Each request acquires the current `Arc<Snapshot>` once and reads
//! listing + provenance from it, so the refresher can never swap a
//! snapshot in between the two reads.

use chrono::{DateTime, Utc};
use rmcp::model::{AnnotateAble, Meta, RawResource, ResourceContents};
use serde_json::{Map, Value, json};

use crate::config;
use crate::source::{SnapshotProvenance, canonical_key};

const URI_PREFIX: &str = "themis://wiki/";

/// Build the resource list for `resources/list`. Pulls the snapshot once
/// so listing and provenance describe the same commit.
pub fn list() -> Vec<rmcp::model::Resource> {
    let snap = config::source().snapshot();
    let provenance = snap.provenance();
    let last_modified = provenance.last_modified;
    let meta = meta_for(provenance);
    let wiki_prefix = format!("{}/", config::WIKI_PREFIX);

    snap.list_prefix(config::WIKI_PREFIX)
        .into_iter()
        .filter_map(|key| {
            // Snapshot keys are canonical (lowercase, no `.md`), so the URI
            // tail is just the key with the `wiki/` prefix stripped.
            let tail = key.strip_prefix(&wiki_prefix)?.to_string();
            let uri = format!("{URI_PREFIX}{tail}");
            let mut raw = RawResource::new(uri, tail).with_mime_type("text/markdown");
            if let Some(m) = meta.clone() {
                raw = raw.with_meta(m);
            }
            Some(annotate_with_timestamp(raw, last_modified))
        })
        .collect()
}

/// Attach the snapshot's `lastModified` annotation if we have one,
/// otherwise return the resource unannotated. `with_timestamp` is the
/// rmcp-idiomatic way to surface this to clients that read annotations
/// rather than `_meta`.
fn annotate_with_timestamp(
    raw: RawResource,
    ts: Option<DateTime<Utc>>,
) -> rmcp::model::Resource {
    match ts {
        Some(t) => raw.with_timestamp(t),
        None => raw.no_annotation(),
    }
}

/// Resolve a `themis://wiki/<tail>` URI back to one [`ResourceContents`]
/// with provenance attached. Returns `None` if the URI's prefix is wrong
/// or the resolved key isn't in the current snapshot — callers convert
/// that into an MCP `resource_not_found` error.
pub fn read(uri: &str) -> Option<ResourceContents> {
    let tail = uri.strip_prefix(URI_PREFIX)?;
    let snap = config::source().snapshot();
    // The URI may have been minted by a different client that still appends
    // `.md` or uses mixed case; canonicalize before lookup so we accept
    // every form that round-trips to the same content.
    let key = canonical_key(&format!("{}/{tail}", config::WIKI_PREFIX));
    let body = snap.read(&key)?;
    let mut contents = ResourceContents::text(body.as_ref(), uri).with_mime_type("text/markdown");
    if let Some(m) = meta_for(snap.provenance()) {
        contents = contents.with_meta(m);
    }
    Some(contents)
}

/// Build the `_meta` blob carrying snapshot provenance. Returns `None` if
/// there's nothing useful to carry (e.g. local source with no git repo).
fn meta_for(p: &SnapshotProvenance) -> Option<Meta> {
    let mut obj: Map<String, Value> = Map::new();
    obj.insert("source".into(), json!(p.source.as_str()));
    if let Some(branch) = &p.branch {
        obj.insert("branch".into(), json!(branch));
    }
    if let Some(sha) = &p.commit_sha {
        obj.insert("commitSha".into(), json!(sha));
    }
    if let Some(ts) = p.last_modified {
        // RFC 3339 — matches the `lastModified` annotation so clients that
        // only look at `_meta` still see the timestamp.
        obj.insert("lastModified".into(), json!(ts.to_rfc3339()));
    }
    if obj.is_empty() {
        None
    } else {
        Some(Meta(obj))
    }
}
