//! Python interpreter setup.
//!
//! `register_site` must be called exactly once per process before any tool
//! imports `themis_tools.*`. `main` invokes it at startup; the unit tests in
//! `tools::hello_world_with_python` register lazily because they share an
//! interpreter across the parallel test runner but have no startup hook.

use std::path::Path;

use pyo3::Python;
use pyo3::types::PyAnyMethods;

/// Append `site_dir` to the interpreter's `sys.path` via `site.addsitedir`.
///
/// Idempotent — safe to call repeatedly with the same dir. Silently no-ops
/// if `site_dir` does not exist (CPython's `addsitedir` checks `os.path
/// .isdir` and returns without error); pure-Rust tools therefore work even
/// when `THEMIS_PYTHON_SITE` points at a missing path, and Python-backed
/// tools surface the error at first call.
pub fn register_site(site_dir: &Path) -> anyhow::Result<()> {
    Python::attach(|py| -> anyhow::Result<()> {
        let site = py
            .import("site")
            .map_err(|e| anyhow::anyhow!("import site failed: {e}"))?;
        // `addsitedir` honours `.pth` files (uv's editable installs use them);
        // a bare sys.path.insert wouldn't.
        site.getattr("addsitedir")
            .map_err(|e| anyhow::anyhow!("site.addsitedir not found: {e}"))?
            .call1((site_dir.to_string_lossy().into_owned(),))
            .map_err(|e| anyhow::anyhow!("addsitedir({site_dir:?}) failed: {e}"))?;
        Ok(())
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    /// Idempotently register `python/.venv/.../site-packages` so the tests
    /// can `import themis_tools.*`. Tests share one interpreter
    /// across threads but have no startup hook, so the first one to run
    /// initialises the site dir for everyone else.
    pub(crate) fn ensure_local_site_registered() {
        static REGISTERED: OnceLock<()> = OnceLock::new();
        REGISTERED.get_or_init(|| {
            super::register_site(&local_venv_site()).expect("register local venv site");
        });
    }

    /// Locate the test-side Python site-packages by globbing for the
    /// `pythonX.Y` directory under `python/.venv/lib`. Panics with an
    /// actionable message if the venv hasn't been created — running
    /// `uv sync` in `python/` fixes it.
    pub(crate) fn local_venv_site() -> PathBuf {
        // mcp-servers/themis-lake/python/.venv/lib/pythonX.Y/site-packages
        let venv = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("python")
            .join(".venv")
            .join("lib");
        let py_dir = std::fs::read_dir(&venv)
            .expect("python/.venv missing — run `uv sync` in python/")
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
}
