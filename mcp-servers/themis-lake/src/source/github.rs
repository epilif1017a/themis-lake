//! GitHub backend for [`crate::source::Source`].
//!
//! `load_snapshot` issues one trees-API call (`/repos/{owner}/{repo}/git/
//! trees/{branch}?recursive=1`) to enumerate every path, filters to wiki +
//! skill files, then fetches each body in parallel via
//! `raw.githubusercontent.com`. The whole working set ends up in one
//! `Snapshot` map that the request path reads lock-free.
//!
//! Authentication is required: the trees API quickly hits the
//! unauthenticated 60-req/hour rate limit, and a missing token in
//! production is almost always a misconfiguration. We fail fast at startup
//! rather than at the first list call.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use tokio::task::JoinSet;

use super::{Snapshot, SnapshotProvenance, SourceKind};

/// Concurrency cap for parallel raw fetches. The wiki + skills together are
/// ~30 files today; 8 in flight keeps GitHub happy and pegs startup latency
/// to roughly four sequential round-trips.
const MAX_CONCURRENT_FETCHES: usize = 8;

/// Per-request HTTP timeout. Without it a hung TCP connection would stall
/// `load_snapshot` indefinitely, blocking `config::init` at startup or
/// wedging the refresh loop in production.
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);

/// Whole-snapshot timeout. Even if every individual request stays under
/// `HTTP_TIMEOUT`, an unbounded chain of retries/redirects shouldn't keep
/// us out of service forever. Sized to comfortably exceed
/// `HTTP_TIMEOUT * (ceil(file_count / MAX_CONCURRENT_FETCHES) + 2)` for
/// today's working set.
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(120);

/// Percent-encode the bytes of a path component for use in a URL path.
/// Anything outside the unreserved set per RFC 3986 gets `%`-escaped — in
/// particular space, `#`, `?`, `%`, `+`, and any non-ASCII byte. We leave
/// `/` un-encoded because it's the directory separator we want preserved.
const PATH_ENCODE_SET: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'%')
    .add(b'+');

fn encode_path(path: &str) -> String {
    utf8_percent_encode(path, PATH_ENCODE_SET).to_string()
}

/// Backend that loads content from a GitHub repository over HTTPS. Holds
/// one preconfigured [`Client`] with the auth + user-agent headers baked
/// in so per-request hot paths only need to call `get(url)`.
pub struct GitHubBackend {
    client: Client,
    owner: String,
    repo: String,
    branch: String,
}

impl GitHubBackend {
    /// Build a backend from a PAT. Validates the token by attempting to use
    /// it as an `Authorization: Bearer …` header value — fails fast here
    /// rather than at the first network call if the token contains an
    /// invalid byte. The header is marked sensitive so it does not appear
    /// in debug logs.
    pub fn new(owner: String, repo: String, branch: String, token: &str) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("themis-lake-mcp-server"),
        );
        headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github+json"));
        let auth = format!("Bearer {token}");
        let mut auth_val = HeaderValue::from_str(&auth).context("invalid THEMIS_GIT_TOKEN")?;
        auth_val.set_sensitive(true);
        headers.insert(AUTHORIZATION, auth_val);

        let client = Client::builder()
            .default_headers(headers)
            .timeout(HTTP_TIMEOUT)
            .connect_timeout(HTTP_TIMEOUT)
            .build()
            .context("build reqwest client")?;
        Ok(Self {
            client,
            owner,
            repo,
            branch,
        })
    }

    /// Build a fresh [`Snapshot`] from the configured GitHub repo. Issues
    /// one commits call to pin the SHA, one trees call to list paths, and
    /// then up to [`MAX_CONCURRENT_FETCHES`] raw fetches at a time. Returns
    /// `Err` if any single fetch fails — partial snapshots would silently
    /// hide content. The whole operation runs under `SNAPSHOT_TIMEOUT` so
    /// a pathological backend never blocks startup or the refresh loop
    /// indefinitely.
    pub async fn load_snapshot(&self) -> Result<Snapshot> {
        tokio::time::timeout(SNAPSHOT_TIMEOUT, self.load_snapshot_inner())
            .await
            .map_err(|_| anyhow!("github snapshot load exceeded {SNAPSHOT_TIMEOUT:?}"))?
    }

    async fn load_snapshot_inner(&self) -> Result<Snapshot> {
        // Resolve branch tip first so the snapshot's provenance reflects the
        // exact commit whose blobs we're about to read.
        let tip = self.fetch_branch_tip().await?;
        // List AND read at the resolved SHA. Listing at the branch ref would
        // race a concurrent push: tree contents could advance past `tip.sha`
        // between the commits and tree calls, leaving us with paths that
        // 404 when fetched at the older SHA.
        let paths = self.list_relevant_paths(&tip.sha).await?;
        let fetcher = Arc::new(RawFetcher {
            client: self.client.clone(),
            owner: self.owner.clone(),
            repo: self.repo.clone(),
            commit: tip.sha.clone(),
        });

        let mut joinset: JoinSet<Result<(String, String)>> = JoinSet::new();
        let mut iter = paths.into_iter();
        let spawn_next = |joinset: &mut JoinSet<_>, path: String| {
            let f = fetcher.clone();
            joinset.spawn(async move { f.fetch(path).await });
        };

        for path in iter.by_ref().take(MAX_CONCURRENT_FETCHES) {
            spawn_next(&mut joinset, path);
        }

        let mut files = BTreeMap::new();
        while let Some(joined) = joinset.join_next().await {
            let (path, body) = joined.context("fetch task join")??;
            files.insert(path, body);
            if let Some(next) = iter.next() {
                spawn_next(&mut joinset, next);
            }
        }

        let provenance = SnapshotProvenance {
            source: SourceKind::GitHub,
            branch: Some(self.branch.clone()),
            commit_sha: Some(tip.sha),
            last_modified: Some(tip.committed_at),
        };
        Ok(Snapshot::build(files, provenance))
    }

    /// Resolve the current branch tip to (sha, committer date). One call to
    /// `GET /repos/{owner}/{repo}/commits/{branch}`.
    async fn fetch_branch_tip(&self) -> Result<BranchTip> {
        let url = format!(
            "https://api.github.com/repos/{owner}/{repo}/commits/{branch}",
            owner = self.owner,
            repo = self.repo,
            branch = encode_path(&self.branch),
        );
        let resp = self.client.get(&url).send().await.context("github commit")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!("github commit {url} returned {status}: {body}"));
        }
        let commit: CommitResponse = resp.json().await.context("decode commit response")?;
        Ok(BranchTip {
            sha: commit.sha,
            committed_at: commit.commit.committer.date,
        })
    }

    /// List every blob under the resolved tree that passes
    /// [`super::is_relevant`]. Pinning to the SHA (not the branch ref)
    /// guarantees the listing matches what the raw fetches will see.
    /// A truncated response is treated as a hard error — silently shipping
    /// a partial snapshot would 404 user requests for content that exists.
    async fn list_relevant_paths(&self, commit: &str) -> Result<Vec<String>> {
        let url = format!(
            "https://api.github.com/repos/{owner}/{repo}/git/trees/{commit}?recursive=1",
            owner = self.owner,
            repo = self.repo,
            commit = encode_path(commit),
        );
        let resp = self.client.get(&url).send().await.context("github trees")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!("github trees {url} returned {status}: {body}"));
        }
        let tree: TreeResponse = resp.json().await.context("decode tree response")?;
        if tree.truncated {
            // The tree API caps responses at 100k entries / 7 MB. If the
            // tree exceeds that limit we'd silently drop files; fail fast
            // and let an operator switch to the contents API per directory
            // instead.
            return Err(anyhow!(
                "github tree response truncated for {url} — refusing to ship a partial snapshot"
            ));
        }
        Ok(tree
            .tree
            .into_iter()
            .filter(|e| e.kind == "blob" && super::is_relevant(&e.path))
            .map(|e| e.path)
            .collect())
    }
}

/// One-per-snapshot fetcher: shares the client + commit SHA across every
/// concurrent raw fetch.
struct RawFetcher {
    client: Client,
    owner: String,
    repo: String,
    commit: String,
}

impl RawFetcher {
    /// Download one file from `raw.githubusercontent.com` at the pinned
    /// SHA. The path is percent-encoded so files whose names contain
    /// `#`, `?`, ` `, `%`, etc. don't blow up URL parsing. Returns
    /// `(path, body)` so the caller can build a map without threading the
    /// input path through extra channels.
    async fn fetch(&self, path: String) -> Result<(String, String)> {
        let url = format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{commit}/{path}",
            owner = self.owner,
            repo = self.repo,
            commit = self.commit,
            path = encode_path(&path),
        );
        let resp = self.client.get(&url).send().await.context("github raw")?;
        let status = resp.status();
        if status != StatusCode::OK {
            // Listed in the tree but not retrievable — fail the whole snapshot
            // rather than silently shipping holes.
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!("github raw {url} returned {status}: {body}"));
        }
        let body: String = resp.text().await.context("read body")?;
        Ok((path, body))
    }
}

/// Subset of the GitHub `git/trees/{sha}` response we actually care about.
#[derive(Debug, Deserialize)]
struct TreeResponse {
    #[serde(default)]
    truncated: bool,
    tree: Vec<TreeEntry>,
}

/// One entry from a tree response. `kind` is `"blob"` for files, `"tree"`
/// for subdirs; we only keep blobs.
#[derive(Debug, Deserialize)]
struct TreeEntry {
    path: String,
    #[serde(rename = "type")]
    kind: String,
}

/// Resolved branch HEAD — the SHA and its commit timestamp. Carried from
/// [`GitHubBackend::fetch_branch_tip`] into the snapshot's provenance.
struct BranchTip {
    sha: String,
    committed_at: DateTime<Utc>,
}

/// Subset of the GitHub `repos/.../commits/{ref}` response we need.
#[derive(Debug, Deserialize)]
struct CommitResponse {
    sha: String,
    commit: CommitMeta,
}

/// Nested `commit` object from a `CommitResponse`.
#[derive(Debug, Deserialize)]
struct CommitMeta {
    committer: CommitAuthor,
}

/// Nested `committer` object — only `date` is read for `last_modified`.
#[derive(Debug, Deserialize)]
struct CommitAuthor {
    date: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files with spaces, `#`, `?`, `%`, `+` (the URL-reserved bunch) must
    /// round-trip through the encoder unmangled — otherwise a wiki author
    /// can take down the whole snapshot by naming a file `foo bar.md`.
    #[test]
    fn encode_path_escapes_reserved_chars() {
        assert_eq!(encode_path("foo bar.md"), "foo%20bar.md");
        assert_eq!(encode_path("a/b#c.md"), "a/b%23c.md");
        assert_eq!(encode_path("a/b?c.md"), "a/b%3Fc.md");
        assert_eq!(encode_path("100%cool.md"), "100%25cool.md");
        assert_eq!(encode_path("a+b.md"), "a%2Bb.md");
    }

    /// Directory separators must NOT be encoded — `raw.githubusercontent.com`
    /// expects `/`, not `%2F`.
    #[test]
    fn encode_path_preserves_slashes() {
        assert_eq!(encode_path("wiki/standards/data_modeling.md"), "wiki/standards/data_modeling.md");
    }
}
