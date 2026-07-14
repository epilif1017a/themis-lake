//! Git source — shallow-clones a GitHub branch into a tempdir.

use anyhow::{Context, Result};

use super::{make_source, Source};
use crate::error::ThemisError;

/// Shallow-clone `https://github.com/<owner>/<repo>` at `branch` into a
/// fresh tempdir and return a [`Source`] rooted at the clone. The
/// tempdir is deleted when the returned [`Source`] is dropped.
pub fn clone_github(repo: &str, branch: &str) -> Result<Source> {
    let url = format!("https://github.com/{repo}.git");
    let tmp = tempfile::tempdir().context("creating tempdir for git clone")?;
    let dest = tmp.path().join("repo");

    let status = std::process::Command::new("git")
        .args(["clone", "--depth", "1", "--single-branch", "--branch", branch])
        .arg(&url)
        .arg(&dest)
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .context("running 'git clone' — is git installed and on PATH?")?;

    if !status.success() {
        return Err(ThemisError::GitCloneFailed {
            url,
            code: status.code().unwrap_or(-1),
        }
        .into());
    }

    Ok(make_source(dest, false, Some(tmp)))
}
