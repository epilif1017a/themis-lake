//! Shared helpers for shelling out to the official `databricks` CLI.
//!
//! Both the hidden `sync-aitools` command and the remote-databricks target
//! depend on the CLI being installed and authenticated; this module centralises
//! the presence check so the two callers can't drift.

use anyhow::Result;

use crate::error::ThemisError;

/// Ensure the `databricks` CLI is on `PATH` and responds to `--version`.
///
/// Returns [`ThemisError::DatabricksCLIMissing`] if the binary can't be
/// spawned and [`ThemisError::DatabricksCLICheckFailed`] if it exits non-zero.
pub fn ensure_available() -> Result<()> {
    let status = std::process::Command::new("databricks")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err(ThemisError::DatabricksCLICheckFailed.into()),
        Err(_) => Err(ThemisError::DatabricksCLIMissing.into()),
    }
}
