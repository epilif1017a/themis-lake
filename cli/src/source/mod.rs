//! Source resolvers — load assets from a GitHub branch.
//!
//! The public CLI only knows how to fetch from GitHub: every install /
//! configure call ends up doing a shallow clone of
//! `https://github.com/<owner>/<repo>` at the chosen branch and walking
//! the resulting tree. The expected layout in any source is:
//!
//! ```text
//! <root>/skills/...
//! <root>/instructions/...
//! <root>/agents/...
//! <root>/mcp-servers/<name>/mcp.toml
//! ```
//!
//! Anything outside those folders is ignored.
//!
//! A hidden `Source::from_local_dir` constructor exists for integration
//! tests (and the `sync-aitools` maintainer command) so they can hand a
//! prepared tempdir to the same walker without involving the network.

mod git;
pub(crate) mod local;

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::asset::{Asset, AssetKind};

/// A resolved source ready to enumerate assets from a local directory tree.
pub struct Source {
    root: PathBuf,
    /// Whether the walker should follow symlinks when collecting assets.
    follow_links: bool,
    /// Held only so a tempdir from a git clone is dropped at the end of the run.
    _temp: Option<tempfile::TempDir>,
}

impl Source {
    /// Shallow-clone `https://github.com/<repo>` at `branch` into a
    /// tempdir and return a [`Source`] rooted at the clone.
    pub fn from_github(repo: &str, branch: &str) -> Result<Self> {
        git::clone_github(repo, branch)
    }

    /// Open a pre-existing local directory as a [`Source`]. Test-only
    /// path; the public CLI never reaches this.
    pub fn from_local_dir(path: &Path) -> Result<Self> {
        local::open(path)
    }

    /// Collect all assets of `kind`.
    pub fn collect(&self, kind: AssetKind) -> Result<Vec<Asset>> {
        local::collect(&self.root, kind, self.follow_links)
    }
}

pub(crate) fn make_source(
    root: PathBuf,
    follow_links: bool,
    temp: Option<tempfile::TempDir>,
) -> Source {
    Source {
        root,
        follow_links,
        _temp: temp,
    }
}

/// Source plus the short human label used in CLI progress output.
///
/// `install::run` and `mcp_configure::run` always need both, so they
/// take `&SourceCtx` instead of two parallel arguments — keeping clippy
/// happy about argument count and the two pipelines symmetric.
#[derive(Clone, Copy)]
pub struct SourceCtx<'a> {
    pub source: &'a Source,
    pub label: &'a str,
}
