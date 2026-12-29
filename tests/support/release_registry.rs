//! Exercise the registry decision without contacting crates.io or uploading a crate.

use anyhow::{Result, ensure};
use assert_cmd::Command;
use rstest::rstest;

use super::{command, job, named_step, parse_workflow, steps};

/// A registry failure must never be treated as evidence of an unpublished version.
#[rstest]
#[case::unpublished("404", "false", true, "publish=true\n")]
#[case::published("200", "false", true, "")]
#[case::yanked("200", "true", false, "")]
#[case::rate_limited("429", "false", false, "")]
#[case::outage("503", "false", false, "")]
fn only_an_absent_version_allows_publication(
    #[case] status: &str,
    #[case] yanked: &str,
    #[case] success: bool,
    #[case] expected: &str,
) -> Result<()> {
    let workflow = parse_workflow()?;
    let sequence = steps(job(&workflow, "publish")?)?;
    let check = command(named_step(
        sequence,
        "Check release provenance and registry state",
    )?)?;
    let doubles = r#"
        git() { if [[ $1 == rev-parse ]]; then echo commit; fi; }
        curl() {
            printf '{"version":{"crate":"mdtablefix","num":"1.0.0","yanked":%s}}' "$YANKED" >"$RUNNER_TEMP/version.json"
            echo "$STATUS"
        }
    "#;
    let directory = tempfile::tempdir()?;
    let result = Command::new("bash")
        .args(["-c", &format!("{doubles}\n{check}")])
        .env("RUNNER_TEMP", directory.path())
        .env("GITHUB_OUTPUT", "/dev/stdout")
        .env("RELEASE_TAG", "v1.0.0")
        .env("STATUS", status)
        .env("YANKED", yanked)
        .output()?;
    ensure!(
        result.status.success() == success,
        "unexpected registry decision for {status}: {result:?}"
    );
    ensure!(
        result.stdout == expected.as_bytes(),
        "unexpected output for {status}: {result:?}"
    );
    Ok(())
}
