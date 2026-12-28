//! Check the effective policy at each package, including the proc-macro boundary.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use toml::Table;

use super::{PACKAGE_MANIFESTS, ROOT_MANIFEST, clippy_lint_level};

/// A local lint table cannot silently weaken the shared assertion or panic policy.
#[rstest]
#[case::assertions("missing_assert_message")]
#[case::expect("expect_used")]
#[case::unwrap("unwrap_used")]
#[case::index("indexing_slicing")]
fn each_package_denies_risky_operations(#[case] lint: &str) -> Result<()> {
    for (name, manifest) in PACKAGE_MANIFESTS {
        let level = clippy_lint_level(manifest, ROOT_MANIFEST, lint)?;
        ensure!(
            level.as_deref() == Some("deny"),
            "{name} must deny clippy::{lint}, found {level:?}"
        );
    }
    Ok(())
}

/// A deny can be overridden inside the crate. Unsafe code must stay forbidden.
#[test]
fn unsafe_code_is_forbidden_in_every_package() -> Result<()> {
    let root: Table = toml::from_str(ROOT_MANIFEST)?;
    let policy = root
        .get("workspace")
        .and_then(|workspace| workspace.get("lints"))
        .and_then(|lints| lints.get("rust"))
        .and_then(|rust| rust.get("unsafe_code"))
        .context("workspace must set rust.unsafe_code")?;
    let level = policy.as_str().or_else(|| policy.get("level")?.as_str());
    ensure!(level == Some("forbid"), "unsafe code policy was {policy}");
    for (name, manifest) in PACKAGE_MANIFESTS {
        let package: Table = toml::from_str(manifest)?;
        let inherits = package
            .get("lints")
            .and_then(|lints| lints.get("workspace"))
            .and_then(toml::Value::as_bool);
        ensure!(
            inherits == Some(true),
            "{name} must inherit the unsafe code ban"
        );
    }
    Ok(())
}
