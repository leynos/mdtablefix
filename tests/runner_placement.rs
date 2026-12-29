//! Holds runner placement: where each lane runs, and for how long.
//!
//! Ubicloud's cache proxy is scoped by ref and a fork's pull request cannot
//! obtain an Ubicloud runner, so a lane that names one selects it by an
//! expression that falls back to the hosted pool and states its own ceiling.
//! The judgement lives in [`placement`] and is driven against constructed
//! expressions and workflows in [`placement_cases`] before it is applied to the
//! real files, because a check run only over this repository's own correct
//! workflows would pass whether or not it detected anything.
//!
//! The CV-005 `CodeScene` contract is not here: `make test-workflow-contracts`
//! runs it from the shared `cv005-contracts` library.

#[path = "runner_placement/matrix.rs"]
mod matrix;
#[path = "runner_placement/matrix_cases.rs"]
mod matrix_cases;
#[path = "runner_placement/placement.rs"]
mod placement;
#[path = "runner_placement/placement_cases.rs"]
mod placement_cases;
#[path = "runner_placement/reader.rs"]
mod reader;

/// The cache writer must compile the workload that the pull request consumes.
/// Comparing only runner labels would miss a change in feature selection.
#[test]
fn seed_compiles_the_pull_request_workload() -> anyhow::Result<()> {
    use anyhow::Context;
    use serde_yaml::Value;

    let workflows = reader::workflows()?;
    let coverage_step = |file: &str, job: &str| -> anyhow::Result<&Value> {
        let workflow = workflows.get(file).context("missing workflow")?;
        workflow["jobs"][job]["steps"]
            .as_sequence()
            .context("missing job steps")?
            .iter()
            .find(|step| {
                step["uses"].as_str().is_some_and(|action| {
                    action.starts_with("leynos/shared-actions/.github/actions/generate-coverage@")
                })
            })
            .with_context(|| format!("missing coverage build in {file}/{job}"))
    };
    let writer = coverage_step("coverage-main.yml", "seed-cache")?;
    let reader = coverage_step("ci.yml", "build-test")?;
    assert_eq!(
        writer["with"]["build-only"], "true",
        "the seed must stop after compiling the instrumented binaries"
    );
    assert_eq!(
        writer["uses"], reader["uses"],
        "coverage action pins must match"
    );
    for key in [
        "features",
        "all-features",
        "all-targets",
        "extra-cargo-args",
        "use-cargo-nextest",
    ] {
        assert_eq!(
            writer["with"][key], reader["with"][key],
            "the seed and pull request must agree on {key}"
        );
    }
    Ok(())
}
