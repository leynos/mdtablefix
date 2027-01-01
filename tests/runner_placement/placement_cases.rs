//! Drives the Ubicloud inventory over constructed workflows, then applies it to
//! the real files.

use anyhow::{Result, ensure};
use rstest::rstest;
use serde_yaml::Value;

use super::{
    placement::{self, Placed},
    reader,
};

/// Parses a fixture through the same reader the real workflows use.
fn parse(source: &str) -> Result<Value> { reader::parse("fixture", source) }

/// Every job that can land on Ubicloud, with the ceiling it states in minutes.
///
/// The inventory is exact, so a new Ubicloud lane without a ceiling, or a
/// ceiling changed, fails here until the change is reviewed.
const PLACEMENTS: [(&str, &str, u64); 2] = [
    ("ci.yml", "build-test", 25),
    ("coverage-main.yml", "coverage-baseline", 10),
];

/// Scenario: constructed workflows state their ceiling in each way.
///
/// Invariant: only a whole number of minutes is read as a ceiling, so a
/// missing key and a string both read as none and the inventory then fails.
#[rstest]
#[case::stated("    timeout-minutes: 30\n", Some(30))]
#[case::missing("", None)]
#[case::a_string("    timeout-minutes: thirty\n", None)]
#[case::an_expression("    timeout-minutes: ${{ inputs.ceiling }}\n", None)]
fn a_ceiling_is_read_only_when_it_is_a_number(
    #[case] key: &str,
    #[case] expected: Option<u64>,
) -> Result<()> {
    let source = format!("on: push\njobs:\n  lane:\n    runs-on: ubicloud-standard-2\n{key}");
    let all: reader::Workflows = [("x.yml".to_owned(), parse(&source)?)].into();
    let placed = placement::placed_jobs(&all);
    ensure!(
        placed
            == [Placed {
                workflow: "x.yml".to_owned(),
                job: "lane".to_owned(),
                ceiling: expected
            }],
        "read {placed:?}"
    );
    Ok(())
}

/// Scenario: the repository's own workflows are read.
///
/// Invariant: exactly the inventoried jobs can land on Ubicloud, and each states
/// its ceiling.
#[test]
fn every_ubicloud_lane_states_a_ceiling() -> Result<()> {
    let all = reader::workflows()?;
    let found: Vec<(String, String, Option<u64>)> = placement::placed_jobs(&all)
        .into_iter()
        .map(|placed| (placed.workflow, placed.job, placed.ceiling))
        .collect();
    let expected: Vec<(String, String, Option<u64>)> = PLACEMENTS
        .iter()
        .map(|(workflow, job, ceiling)| {
            ((*workflow).to_owned(), (*job).to_owned(), Some(*ceiling))
        })
        .collect();
    ensure!(found == expected, "found {found:?}, expected {expected:?}");
    Ok(())
}

/// A job whose `runs-on` reads a matrix value, with one row placed by the given
/// runner value and the others hosted or native.
fn matrix_job(reference: &str, ubicloud_row: &str) -> String {
    format!(
        concat!(
            "on: push\njobs:\n  lane:\n    runs-on: {reference}\n",
            "    strategy:\n      matrix:\n        include:\n",
            "          - runner: {row}\n            os: linux\n",
            "          - runner: macos-15\n            os: macos\n",
        ),
        reference = reference,
        row = ubicloud_row,
    )
}

/// Scenario: a matrix job with only hosted and native rows.
///
/// Invariant: it is not inventoried, so a matrix that never names Ubicloud
/// needs no ceiling.
#[test]
fn a_matrix_of_hosted_rows_is_not_inventoried() -> Result<()> {
    let source = matrix_job("${{ matrix.runner }}", "ubuntu-latest");
    let all: reader::Workflows = [("x.yml".to_owned(), parse(&source)?)].into();
    ensure!(
        placement::placed_jobs(&all).is_empty(),
        "a hosted matrix was inventoried"
    );
    Ok(())
}

/// Scenario: a matrix property is *named* for Ubicloud but every value of it is
/// hosted.
///
/// Invariant: the job is not inventoried, because only a value places a job.
#[test]
fn a_property_name_is_not_a_runner_label() -> Result<()> {
    let source = concat!(
        "on: push\njobs:\n  lane:\n    runs-on: ${{ matrix.ubicloud_runner }}\n",
        "    strategy:\n      matrix:\n        include:\n",
        "          - ubicloud_runner: ubuntu-latest\n",
    );
    let all: reader::Workflows = [("x.yml".to_owned(), parse(source)?)].into();
    ensure!(
        placement::placed_jobs(&all).is_empty(),
        "a hosted matrix was inventoried"
    );
    Ok(())
}
