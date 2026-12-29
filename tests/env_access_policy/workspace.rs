//! Exercise workspace lint selection and the Make recipes without launching a compiler.

use anyhow::{Context, Result, ensure};

use super::{PACKAGE_MANIFESTS, ROOT_MANIFEST};

/// Both named packages must participate even if local lint levels happen to agree.
#[test]
fn both_packages_inherit_workspace_lints() -> Result<()> {
    let root: toml::Table = toml::from_str(ROOT_MANIFEST)?;
    let members = root["workspace"]["members"]
        .as_array()
        .context("workspace members should be an array")?;
    for (path, source) in PACKAGE_MANIFESTS {
        let directory = path.strip_suffix("/Cargo.toml").unwrap_or(".");
        ensure!(
            members
                .iter()
                .any(|entry| entry.as_str() == Some(directory)),
            "{path} must be an explicit workspace member"
        );
        let package: toml::Table = toml::from_str(source)?;
        ensure!(
            package["lints"]["workspace"].as_bool() == Some(true),
            "{path} must inherit the workspace lint policy"
        );
    }
    Ok(())
}

/// Exercise the real aggregate recipe. Each stand-in reports its arguments
/// before failing the selected invocation, so a missing tool cannot pass as a
/// correctly propagated failure.
#[cfg(unix)]
#[rstest::rstest]
#[case::success("", true)]
#[case::clippy("clippy", false)]
#[case::rustdoc("doc", false)]
#[case::whitaker("whitaker", false)]
fn lint_propagates_tool_failures(#[case] fail: &str, #[case] success: bool) -> Result<()> {
    let output = std::process::Command::new("make")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_remove("MAKEFLAGS")
        .env_remove("MFLAGS")
        .env_remove("CLIPPY_FLAGS")
        .env("FAIL_TOOL", fail)
        .env("RUSTDOCFLAGS", "--document-private-items")
        .env("CARGO_ENCODED_RUSTDOCFLAGS", "-Awarnings")
        .args([
            "-s",
            "-o",
            "interrogate",
            "-o",
            "check-static-regexes",
            "-o",
            "check-verification-ledger",
            "-o",
            "yamllint",
            "-o",
            "actionlint",
            "BUILD_JOBS=",
            concat!(
                r#"CARGO=sh -c 'echo "$$*"; if [ "$$1" = doc ]; then "#,
                r#"echo "flags=$$RUSTDOCFLAGS encoded=$$CARGO_ENCODED_RUSTDOCFLAGS"; "#,
                r#"fi; test "$$FAIL_TOOL" != "$$1"' cargo"#,
            ),
            concat!(
                r#"WHITAKER=sh -c 'echo "whitaker $$*"; "#,
                r#"echo "driver=$$RUSTFLAGS dylint=$$DYLINT_RUSTFLAGS"; "#,
                r#"test "$$FAIL_TOOL" != whitaker' whitaker"#,
            ),
            "lint",
        ])
        .output()?;
    let stdout = String::from_utf8(output.stdout)?;
    assert_eq!(
        output.status.success(),
        success,
        "unexpected lint status for {fail:?} with {stdout:?} and {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lines: Vec<_> = stdout.lines().collect();
    if success {
        for expected in [
            "clippy --workspace --all-targets --all-features -- -D warnings",
            "doc --workspace --all-features --no-deps",
            "flags=--document-private-items -D warnings encoded=",
            "whitaker --all -- --workspace --all-targets --all-features",
            "driver=-D warnings dylint=-D warnings",
        ] {
            ensure!(
                lines.contains(&expected),
                "missing {expected} in {stdout:?}"
            );
        }
    } else {
        ensure!(
            lines
                .iter()
                .any(|line| line.split_whitespace().next() == Some(fail)),
            "make failed without invoking {fail} in {stdout:?}"
        );
    }
    Ok(())
}
