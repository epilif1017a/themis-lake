//! Integration tests for themis CLI.

use assert_cmd::cargo::CommandCargoExt;
use assert_fs::prelude::*;
use assert_fs::TempDir;
use std::process::Command;

/// Run the already-built `themis` binary directly. Cargo's `CARGO_BIN_EXE_*`
/// mechanism (via `assert_cmd`) avoids the `cargo run` overhead that would
/// otherwise dominate this suite's wall-clock.
fn run_themis(args: &[&str]) -> std::process::Output {
    Command::cargo_bin("themis")
        .expect("locating themis binary")
        .args(args)
        .output()
        .expect("Failed to run themis")
}

/// Variant that sets `HOME` (and clears `USERPROFILE`) so `--user` writes are
/// directed at a sandbox tempdir instead of the real user profile. Also clears
/// `XDG_CONFIG_HOME` so Linux CI (which sets it) doesn't pull writes outside
/// the sandbox.
fn run_themis_with_home(home: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::cargo_bin("themis")
        .expect("locating themis binary")
        .env("HOME", home)
        .env_remove("USERPROFILE")
        .env_remove("XDG_CONFIG_HOME")
        .args(args)
        .output()
        .expect("Failed to run themis")
}

#[test]
fn test_install_skills_with_include_filter() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    // Create test source structure
    source
        .child("skills/create-table/SKILL.md")
        .write_str("# Create Table\nTest skill")
        .unwrap();
    source
        .child("skills/create-metric/SKILL.md")
        .write_str("# Create Metric\nAnother test skill")
        .unwrap();
    source
        .child("skills/unwanted/SKILL.md")
        .write_str("# Unwanted\nShould not be installed")
        .unwrap();

    // Run install with --include filter
    let output = run_themis(&[
        "install",
        "skills",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
        "--include",
        "create-table",
        "--include",
        "create-metric",
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Verify only specified skills were installed
    assert!(target
        .child(".claude/skills/create-table/SKILL.md")
        .exists());
    assert!(target
        .child(".claude/skills/create-metric/SKILL.md")
        .exists());
    assert!(!target.child(".claude/skills/unwanted/SKILL.md").exists());

    // Verify content
    target
        .child(".claude/skills/create-table/SKILL.md")
        .assert("# Create Table\nTest skill");
}

#[test]
fn test_install_all_skills_without_filter() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    // Create test source structure
    source
        .child("skills/skill-a/SKILL.md")
        .write_str("Skill A")
        .unwrap();
    source
        .child("skills/skill-b/SKILL.md")
        .write_str("Skill B")
        .unwrap();

    // Run install without filter
    let output = run_themis(&[
        "install",
        "skills",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(output.status.success());

    // Verify all skills were installed
    assert!(target.child(".claude/skills/skill-a/SKILL.md").exists());
    assert!(target.child(".claude/skills/skill-b/SKILL.md").exists());
}

#[test]
fn test_claude_md_append_with_duplicate_detection() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    // Create instruction in source
    source
        .child("instructions/INSTRUCTION.md")
        .write_str("# Test Instruction\nSome content here.")
        .unwrap();

    // First install
    let output1 = run_themis(&[
        "install",
        "instructions",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
        "--force",
    ]);

    if !output1.status.success() {
        eprintln!("=== First install failed ===");
        eprintln!("STDOUT:\n{}", String::from_utf8_lossy(&output1.stdout));
        eprintln!("STDERR:\n{}", String::from_utf8_lossy(&output1.stderr));
        eprintln!("========================");
    }
    assert!(
        output1.status.success(),
        "First install failed"
    );
    let claude_md = target.child(".claude/CLAUDE.md");
    assert!(claude_md.exists());

    let first_content = std::fs::read_to_string(claude_md.path()).unwrap();

    // Second install (should detect duplicate)
    let output2 = run_themis(&[
        "install",
        "instructions",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
        "--force",
    ]);

    assert!(output2.status.success());
    let second_content = std::fs::read_to_string(claude_md.path()).unwrap();

    // Content should be identical (no duplication)
    assert_eq!(first_content, second_content);
    assert!(String::from_utf8_lossy(&output2.stdout).contains("already contains"));
}

#[test]
fn test_claude_md_requires_force_when_exists() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    // Pre-create CLAUDE.md
    target
        .child(".claude/CLAUDE.md")
        .write_str("# Existing content")
        .unwrap();

    // Create instruction in source
    source
        .child("instructions/NEW.md")
        .write_str("# New Instruction")
        .unwrap();

    // Try install without --force (should fail)
    let output = run_themis(&[
        "install",
        "instructions",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{}{}", stdout, stderr);

    assert!(
        combined.contains("CLAUDE.md exists")
            || combined.contains("installation(s) failed")
            || combined.contains("✗"),
        "Expected force flag error or installation failure, got stdout: {}, stderr: {}",
        stdout,
        stderr
    );
}

#[test]
fn test_unsafe_path_rejection() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    // Try to create a malicious path (this should be caught)
    // Note: We're testing the safety check, not actually creating the file
    source
        .child("skills/../../../etc/SKILL.md")
        .write_str("malicious")
        .ok(); // May fail to create, that's fine

    let _output = run_themis(&[
        "install",
        "skills",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    // Should either succeed with no files (filtered out) or fail gracefully
    // The important thing is that no files escape the target directory
    let etc_path = target.child("../../../etc/SKILL.md");
    assert!(!etc_path.exists());
}

#[test]
fn test_copilot_target() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("skills/test-skill/SKILL.md")
        .write_str("Test")
        .unwrap();

    let output = run_themis(&[
        "install",
        "skills",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "copilot",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(output.status.success());
    assert!(target
        .child(".github/skills/test-skill/SKILL.md")
        .exists());
}

#[test]
fn test_mcp_configure_stdio_claude() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("mcp-servers/themis-lake/mcp.toml")
        .write_str(
            r#"
name = "themis-lake"

[transport.stdio]
command = "themis-lake-mcp"
args = ["--mode", "prod"]
env = { LOG = "info" }

[transport.http]
url = "https://example.com/mcp"
"#,
        )
        .unwrap();
    // Extra files in the server dir should be ignored.
    source
        .child("mcp-servers/themis-lake/Dockerfile")
        .write_str("FROM scratch")
        .unwrap();

    let output = run_themis(&[
        "mcp",
        "configure",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--transport",
        "stdio",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let cfg = target.child(".mcp.json");
    assert!(cfg.exists(), "expected .mcp.json to be created");

    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(cfg.path()).unwrap()).unwrap();
    assert_eq!(parsed["mcpServers"]["themis-lake"]["command"], "themis-lake-mcp");
    assert_eq!(parsed["mcpServers"]["themis-lake"]["args"][0], "--mode");
    assert!(parsed["mcpServers"]["themis-lake"].get("type").is_none());
}

#[test]
fn test_mcp_configure_http_copilot() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("mcp-servers/example/mcp.toml")
        .write_str(
            r#"
name = "example"

[transport.http]
url = "https://example.com/mcp"
headers = { Authorization = "${TOKEN}" }
"#,
        )
        .unwrap();

    let output = run_themis(&[
        "mcp",
        "configure",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "copilot",
        "--transport",
        "http",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let cfg = target.child(".vscode/mcp.json");
    assert!(cfg.exists());

    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(cfg.path()).unwrap()).unwrap();
    assert_eq!(parsed["servers"]["example"]["type"], "http");
    assert_eq!(parsed["servers"]["example"]["url"], "https://example.com/mcp");
    // VS Code's `mcp.json` resolves `${env:VAR}` against the host
    // environment at run time, so the manifest's `${TOKEN}` is rewritten
    // into that form.
    assert_eq!(
        parsed["servers"]["example"]["headers"]["Authorization"],
        "${env:TOKEN}"
    );
}

#[test]
fn test_mcp_configure_requires_transport_flag() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("mcp-servers/x/mcp.toml")
        .write_str(
            r#"
name = "x"
[transport.stdio]
command = "c"
"#,
        )
        .unwrap();

    let output = run_themis(&[
        "mcp",
        "configure",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(!output.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("--transport"),
        "expected --transport error, got: {}",
        combined
    );
}

#[test]
fn test_install_agents() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("agents/test-agent/AGENT.md")
        .write_str("Agent definition")
        .unwrap();

    let _output = run_themis(&[
        "install",
        "agents",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "claude",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    // Verify the agent was installed
    assert!(target.child(".claude/agents/test-agent/AGENT.md").exists());
}

#[test]
fn test_user_scope_writes_under_home_claude_dir() {
    let source = TempDir::new().unwrap();
    let home = TempDir::new().unwrap();

    source
        .child("skills/user-skill/SKILL.md")
        .write_str("global skill")
        .unwrap();

    let output = run_themis_with_home(
        home.path(),
        &[
            "install",
            "skills",
            "--source-dir",
            source.path().to_str().unwrap(),
            "--target",
            "claude",
            "--user",
        ],
    );

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    // With --user, Claude writes to ~/.claude/, not <repo>/.claude/.
    assert!(home
        .child(".claude/skills/user-skill/SKILL.md")
        .exists());
}

#[test]
fn test_user_scope_rejected_for_geniecode() {
    let source = TempDir::new().unwrap();
    source
        .child("skills/foo/SKILL.md")
        .write_str("x")
        .unwrap();

    let output = run_themis(&[
        "install",
        "skills",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--scope",
        "remote",
        "--target",
        "geniecode",
        "--user",
    ]);

    assert!(!output.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        combined.contains("--user is not supported"),
        "expected --user rejection, got: {}",
        combined
    );
}

#[test]
fn test_user_flag_no_longer_requires_mcp() {
    // Regression: pre-pivot, --user was tied to mcp-servers. It now applies
    // to every asset kind for local targets that have a user-profile folder.
    let source = TempDir::new().unwrap();
    let home = TempDir::new().unwrap();

    source
        .child("skills/x/SKILL.md")
        .write_str("y")
        .unwrap();

    let output = run_themis_with_home(
        home.path(),
        &[
            "install",
            "skills",
            "--source-dir",
            source.path().to_str().unwrap(),
            "--target",
            "claude",
            "--user",
        ],
    );
    assert!(output.status.success());
}

#[test]
fn test_opencode_target_installs_skills_and_agents() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("skills/test-skill/SKILL.md")
        .write_str("# Test skill")
        .unwrap();
    source
        .child("agents/test-agent/AGENT.md")
        .write_str("# Test agent")
        .unwrap();

    let output = run_themis(&[
        "install",
        "all",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "opencode",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(target
        .child(".opencode/skills/test-skill/SKILL.md")
        .exists());
    assert!(target
        .child(".opencode/agents/test-agent/AGENT.md")
        .exists());
}

#[test]
fn test_opencode_target_appends_instructions_to_agents_md() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("instructions/RULES.md")
        .write_str("Use prettier and eslint.")
        .unwrap();

    let output = run_themis(&[
        "install",
        "instructions",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "opencode",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let agents_md = target.child("AGENTS.md");
    assert!(agents_md.exists());
    agents_md.assert("Use prettier and eslint.");

    // A second install with the same content should be a dedup no-op.
    let output2 = run_themis(&[
        "install",
        "instructions",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "opencode",
        "--dir",
        target.path().to_str().unwrap(),
    ]);
    assert!(output2.status.success());
    assert!(String::from_utf8_lossy(&output2.stdout).contains("already contains"));
}

#[test]
fn test_opencode_mcp_stdio_emits_local_type_and_command_array() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("mcp-servers/themis-lake/mcp.toml")
        .write_str(
            r#"
name = "themis-lake"

[transport.stdio]
command = "themis-lake-mcp"
args = ["--mode", "prod"]
env = { THEMIS_GIT_TOKEN = "${THEMIS_GIT_TOKEN}" }
"#,
        )
        .unwrap();

    let output = run_themis(&[
        "mcp",
        "configure",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "opencode",
        "--transport",
        "stdio",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let cfg = target.child("opencode.json");
    assert!(cfg.exists(), "expected opencode.json to be created");

    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(cfg.path()).unwrap()).unwrap();
    let entry = &parsed["mcp"]["themis-lake"];
    assert_eq!(entry["type"], "local");
    assert_eq!(entry["enabled"], true);
    assert_eq!(entry["command"][0], "themis-lake-mcp");
    assert_eq!(entry["command"][1], "--mode");
    assert_eq!(entry["command"][2], "prod");
    // opencode uses `environment`, not `env`, and resolves placeholders
    // written as `{env:VAR}`. The CLI rewrites the manifest's standard
    // `${VAR}` form into that.
    assert_eq!(entry["environment"]["THEMIS_GIT_TOKEN"], "{env:THEMIS_GIT_TOKEN}");
    assert!(entry.get("env").is_none());
    assert!(entry.get("args").is_none());
}

#[test]
fn test_opencode_mcp_http_emits_remote_type() {
    let source = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();

    source
        .child("mcp-servers/example/mcp.toml")
        .write_str(
            r#"
name = "example"

[transport.http]
url = "https://example.com/mcp"
headers = { Authorization = "${TOKEN}" }
"#,
        )
        .unwrap();

    let output = run_themis(&[
        "mcp",
        "configure",
        "--source-dir",
        source.path().to_str().unwrap(),
        "--target",
        "opencode",
        "--transport",
        "http",
        "--dir",
        target.path().to_str().unwrap(),
    ]);

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let cfg = target.child("opencode.json");
    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(cfg.path()).unwrap()).unwrap();
    let entry = &parsed["mcp"]["example"];
    assert_eq!(entry["type"], "remote");
    assert_eq!(entry["url"], "https://example.com/mcp");
    assert_eq!(entry["enabled"], true);
    // opencode resolves `{env:VAR}` against the host environment.
    assert_eq!(entry["headers"]["Authorization"], "{env:TOKEN}");
}

/// `themis config set` writes `~/.themis/config` in env-file format,
/// and a follow-up `themis config show` reads the same values back.
/// Sandboxed via `HOME` so the test never touches the real config file.
#[test]
fn test_config_set_then_show_round_trip() {
    let home = TempDir::new().unwrap();
    let set = run_themis_with_home(
        home.path(),
        &[
            "config",
            "set",
            "--repo",
            "acme/themis-lake",
            "--branch",
            "trunk",
            "--themis-git-token",
            "ghp_abc123",
        ],
    );
    assert!(
        set.status.success(),
        "config set failed: {}",
        String::from_utf8_lossy(&set.stderr)
    );

    let cfg = home.child(".themis/config");
    assert!(cfg.exists(), "expected ~/.themis/config to be written");
    let body = std::fs::read_to_string(cfg.path()).unwrap();
    // Env-file format, one KEY=VALUE per line — owner/repo split into two keys.
    assert!(body.contains("THEMIS_GIT_OWNER=acme"), "body: {body}");
    assert!(body.contains("THEMIS_GIT_REPO=themis-lake"), "body: {body}");
    assert!(body.contains("THEMIS_GIT_BRANCH=trunk"), "body: {body}");
    assert!(body.contains("THEMIS_GIT_TOKEN=ghp_abc123"), "body: {body}");

    let show = run_themis_with_home(home.path(), &["config", "show"]);
    assert!(show.status.success());
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(stdout.contains("acme/themis-lake"), "show output: {stdout}");
    assert!(stdout.contains("trunk"), "show output: {stdout}");
    // `show` redacts the token by reporting only whether it's set.
    assert!(stdout.contains("<set>"), "show output: {stdout}");
    assert!(
        !stdout.contains("ghp_abc123"),
        "show must not leak the raw token: {stdout}"
    );
}

/// `--databricks-profile` writes `DATABRICKS_CONFIG_PROFILE` into
/// `~/.themis/config`; the ai-dev-kit MCP wrapper sources that file at
/// launch to pick the Databricks profile without depending on the MCP
/// host's ambient env.
#[test]
fn test_config_set_databricks_profile() {
    let home = TempDir::new().unwrap();
    let set = run_themis_with_home(
        home.path(),
        &[
            "config",
            "set",
            "--databricks-profile",
            "prod-workspace",
        ],
    );
    assert!(
        set.status.success(),
        "config set failed: {}",
        String::from_utf8_lossy(&set.stderr)
    );

    let cfg = home.child(".themis/config");
    let body = std::fs::read_to_string(cfg.path()).unwrap();
    assert!(
        body.contains("DATABRICKS_CONFIG_PROFILE=prod-workspace"),
        "body: {body}"
    );

    let show = run_themis_with_home(home.path(), &["config", "show"]);
    let stdout = String::from_utf8_lossy(&show.stdout);
    assert!(
        stdout.contains("prod-workspace"),
        "show should surface the profile: {stdout}"
    );
}

/// With no flag, no `THEMIS_REPO`, and no config file, `themis install`
/// must fail loudly — never silently fall back to a built-in upstream.
#[test]
fn test_install_errors_when_no_source_configured() {
    let home = TempDir::new().unwrap();
    let target = TempDir::new().unwrap();
    let output = Command::cargo_bin("themis")
        .expect("locating themis binary")
        .env("HOME", home.path())
        .env_remove("USERPROFILE")
        .env_remove("THEMIS_REPO")
        .env_remove("THEMIS_BRANCH")
        .args([
            "install",
            "skills",
            "--target",
            "claude",
            "--dir",
            target.path().to_str().unwrap(),
        ])
        .output()
        .expect("Failed to run themis");

    assert!(!output.status.success(), "expected failure when source unset");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no source repo configured"),
        "expected hint about missing source, got: {stderr}"
    );
    assert!(
        stderr.contains("themis config set"),
        "expected hint to mention `themis config set`, got: {stderr}"
    );
}

#[test]
fn test_opencode_user_scope_writes_under_config_home() {
    let source = TempDir::new().unwrap();
    let home = TempDir::new().unwrap();

    source
        .child("skills/user-skill/SKILL.md")
        .write_str("global skill")
        .unwrap();

    let output = run_themis_with_home(
        home.path(),
        &[
            "install",
            "skills",
            "--source-dir",
            source.path().to_str().unwrap(),
            "--target",
            "opencode",
            "--user",
        ],
    );

    assert!(
        output.status.success(),
        "Command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    // With --user, opencode writes under $XDG_CONFIG_HOME / ~/.config/opencode.
    assert!(home
        .child(".config/opencode/skills/user-skill/SKILL.md")
        .exists());
}
