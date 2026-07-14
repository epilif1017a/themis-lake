use pyo3::Python;
use pyo3::ffi::c_str;
use pyo3::types::{PyAnyMethods, PyModule};
use rmcp::{
    ErrorData as McpError, handler::server::wrapper::Parameters, model::CallToolResult, schemars,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct HelloWorldParams {
    /// The name to greet.
    pub name: String,
}

/// Synchronous tool entry point. Wraps [`run_python_greeting`] and turns
/// any anyhow error into an [`McpError::internal_error`] so the failure
/// surfaces in MCP responses rather than crashing the server.
pub fn call(
    Parameters(HelloWorldParams { name }): Parameters<HelloWorldParams>,
) -> Result<CallToolResult, McpError> {
    let greeting = run_python_greeting(&name).map_err(|e| {
        McpError::internal_error(
            "Python greeting failed",
            Some(json!({ "error": e.to_string() })),
        )
    })?;
    Ok(CallToolResult::success(vec![rmcp::model::Content::text(
        greeting,
    )]))
}

/// Acquire the GIL, import `themis_tools.hello_world`, call `greet(name)`,
/// and extract the string return value. Every failure mode (import,
/// missing attr, Python exception, non-string return) is captured into a
/// distinct anyhow error so logs point at the actual problem instead of
/// "Python failed".
fn run_python_greeting(name: &str) -> anyhow::Result<String> {
    Python::attach(|py| {
        let module = PyModule::import(py, c_str!("themis_tools.hello_world"))
            .map_err(|e| anyhow::anyhow!("import themis_tools.hello_world failed: {e}"))?;
        let greet = module
            .getattr("greet")
            .map_err(|e| anyhow::anyhow!("missing greet function: {e}"))?;
        let result = greet
            .call1((name,))
            .map_err(|e| anyhow::anyhow!("greet({name:?}) raised: {e}"))?;
        result
            .extract::<String>()
            .map_err(|e| anyhow::anyhow!("greet must return str: {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::python::test_support::ensure_local_site_registered;

    /// Happy path: cowsay is importable and `greet("World")` produces both
    /// the greeting line and the cow ASCII.
    #[test]
    fn greets_with_name() {
        ensure_local_site_registered();
        let out = run_python_greeting("World").unwrap();
        assert!(out.contains("Hello, World, from Python!"), "got: {out}");
        assert!(out.contains("(oo)"), "expected cowsay art, got: {out}");
    }

    /// Catches issues where the name is mangled by escaping/encoding before
    /// reaching Python — `&` is the canonical "watch your shell quoting"
    /// character.
    #[test]
    fn greets_with_special_characters() {
        ensure_local_site_registered();
        let out = run_python_greeting("Alice & Bob").unwrap();
        assert!(
            out.contains("Hello, Alice & Bob, from Python!"),
            "got: {out}"
        );
    }

    /// Drives the full [`call`] wrapper end-to-end, asserting both the
    /// error flag and the text content the MCP transport will serialise.
    #[test]
    fn tool_returns_success_result() {
        ensure_local_site_registered();
        let result = call(Parameters(HelloWorldParams {
            name: "World".into(),
        }))
        .unwrap();
        assert!(!result.is_error.unwrap_or(false));
        let text = result.content[0].raw.as_text().unwrap().text.as_str();
        assert!(text.contains("Hello, World, from Python!"));
        assert!(text.contains("(oo)"));
    }
}
