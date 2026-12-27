//! Mutation-gate attribution checks with the existing scoped fake runner.
//!
//! A negative control is only evidence if it fails for its stated reason. Each
//! gate is therefore driven through the fake runner in every shape its logic
//! distinguishes: the intended rejection, that rejection followed by a
//! trigger-suggestion note, a run that verifies, a runner that never reaches
//! the verifier, a failure attributed to an unrelated module, a failure that is
//! not a failed postcondition, a postcondition failure with no source location,
//! a coded compiler error, an error with two source locations, the omission of
//! each pinned string in turn, and a transcript that reports every pin but not
//! in the error block that claims it.
//!
//! This file holds the verdict machinery and the classifier gate's own table.
//! The contract and production gates share one table each in the child modules
//! below: they differ only in which target and transcript a case names, so one
//! function per family keeps every case comparable and gives the tables a
//! single place to grow. The split also keeps each file under the module-size
//! ceiling `AGENTS.md` and the Whitaker suite enforce.

use anyhow::{Context, Result, ensure};
use rstest::rstest;

use super::{fake_prover_tools, make_command, runner_log};

/// One fake run's shape and the verdict its gate must give it.
///
/// The attributing gates answer the same question and differ only in these six
/// values, so the expectation travels as one record. Passing them positionally
/// made every call site a place to transpose two adjacent strings, which would
/// have swapped a diagnostic for a confirmation without failing to compile.
#[derive(Clone, Copy, Debug)]
pub(super) struct GateExpectation {
    /// The Makefile target under test.
    pub(super) target: &'static str,
    /// The fake runner's mode, which selects the injected transcript.
    pub(super) mode: &'static str,
    /// Whether this shape is a detection the gate should accept.
    pub(super) should_succeed: bool,
    /// Text the gate's standard error must contain on a refusal.
    pub(super) diagnostic: Option<&'static str>,
    /// Text the gate's standard output must contain on the intended rejection.
    pub(super) confirmation: Option<&'static str>,
    /// The mirror directory the handoff check looks for in the runner's log.
    pub(super) proof_dir_marker: &'static str,
}

/// The verdict a gate gave a fake run, checked against what it should give.
pub(super) fn assert_gate_verdict(expectation: GateExpectation) -> Result<()> {
    let GateExpectation {
        target,
        mode,
        should_succeed,
        diagnostic: expected_diagnostic,
        confirmation: expected_confirmation,
        proof_dir_marker,
    } = expectation;
    let runner = fake_prover_tools(mode)?;
    let output = make_command(target, &runner)
        .output()
        .with_context(|| format!("run make {target} with fake prover-tools"))?;
    assert_eq!(
        output.status.success(),
        should_succeed,
        "{target} in mode {mode}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    if let Some(expected) = expected_diagnostic {
        let stderr = String::from_utf8_lossy(&output.stderr);
        ensure!(
            stderr.contains(expected),
            "{target} in mode {mode} should report {expected:?}, got: {stderr}"
        );
    }
    if let Some(expected) = expected_confirmation {
        let stdout = String::from_utf8_lossy(&output.stdout);
        ensure!(
            stdout.contains(expected),
            "{target} in mode {mode} should confirm {expected:?}"
        );
    }
    ensure!(
        runner_log(&runner)?
            .lines()
            .any(|line| line.contains(proof_dir_marker)),
        "{target} should hand the verifier its mirrored proof tree"
    );
    Ok(())
}

/// Only a completed output-classification failure is a successful mutation control.
#[rstest]
#[case::class_postcondition("mutation_class_rejected", true)]
#[case::missing_matcher("mutation_missing_matcher", false)]
#[case::unexpected_success("mutation_accepted", false)]
#[case::runner_failure("mutation_runner_failure", false)]
#[case::equality_only("mutation_equality_only", false)]
#[case::invariant_only("mutation_invariant_only", false)]
fn mutation_gate_requires_output_classification_failure(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
) -> Result<()> {
    let runner = fake_prover_tools(mode)?;
    let output = make_command("verus-mutation", &runner)
        .output()
        .context("run make verus-mutation with fake prover-tools")?;
    assert_eq!(
        output.status.success(),
        should_succeed,
        "mutation mode {mode}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    if !should_succeed {
        let stderr = String::from_utf8_lossy(&output.stderr);
        ensure!(
            stderr.contains("ATX separator mutation unexpectedly verified")
                || stderr.contains("no error block in classify_kernel_predicates.rs")
                || stderr
                    .contains("did not fail the executable output-classification postcondition")
        );
    }
    ensure!(
        runner_log(&runner)?
            .lines()
            .any(|line| line.contains(".atx-mutation-"))
    );
    Ok(())
}

/// The contract gates' shapes, one row per shape and gate.
///
/// Declared here rather than in `plan_spec.rs`'s test neighbours so the table
/// travels with the verdict machinery it uses.
#[path = "verus_mutation_checks_contract.rs"]
mod contract;

/// The production and specification gates' shapes.
#[path = "verus_mutation_checks_production.rs"]
mod production;
