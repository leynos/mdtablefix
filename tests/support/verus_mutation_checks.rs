//! Mutation-gate attribution checks with the existing scoped fake runner.
//!
//! A negative control is only evidence if it fails for its stated reason, so
//! the contract gates are exercised in thirteen shapes: the intended rejection,
//! the same rejection followed by a trigger-suggestion note, a run that
//! verifies, a runner that never reaches the verifier, a failure attributed to
//! an unrelated module, a failure that is not a failed postcondition at all, a
//! postcondition failure with no source location, an intended rejection sitting
//! beside a coded compiler error, one carrying two source locations, three that
//! fail inside the right module while omitting exactly one of the strings the
//! gate pins — the clause or witness name, the failed postcondition, or the
//! verifier's results line — and one that reports every pinned string but not
//! in the error block that claims it. Only the first two may pass, and the
//! second is there because a note's own location is not a second location of
//! the error above it. The last four exist because a gate's pins are claims
//! too: without a case for each, deleting a pin or searching the whole
//! transcript would leave every test passing.

use anyhow::{Context, Result, ensure};
use rstest::rstest;

use super::{fake_prover_tools, make_command, runner_log};

/// One fake run's shape and the verdict its gate must give it.
///
/// The gates answer the same question and differ only in these six values, so
/// the expectation travels as one record. Passing them positionally made every
/// call site a place to transpose two adjacent strings, which would have
/// swapped a diagnostic for a confirmation without failing to compile.
#[derive(Clone, Copy)]
struct GateExpectation {
    /// The Makefile target under test.
    target: &'static str,
    /// The fake runner's mode, which selects the injected transcript.
    mode: &'static str,
    /// Whether this shape is a detection the gate should accept.
    should_succeed: bool,
    /// Text the gate's standard error must contain on a refusal.
    diagnostic: Option<&'static str>,
    /// Text the gate's standard output must contain on the intended rejection.
    confirmation: Option<&'static str>,
    /// The mirror directory the handoff check looks for in the runner's log.
    proof_dir_marker: &'static str,
}

/// The verdict a gate gave a fake run, checked against what it should give.
fn assert_gate_verdict(expectation: GateExpectation) -> Result<()> {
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

/// The normalized-emission gate rejects only a failure it can attribute.
#[rstest]
#[case::consumer_and_witness(
    "emission_rejected",
    true,
    None,
    Some("confirmed the expected read-back rejection")
)]
#[case::intended_rejection_then_note(
    "emission_trigger_note",
    true,
    None,
    Some("confirmed the expected read-back rejection")
)]
#[case::unexpected_success(
    "emission_accepted",
    false,
    Some("Normalized-emission mutation unexpectedly verified"),
    None
)]
#[case::runner_failure(
    "emission_runner_failure",
    false,
    Some("Verifier reported no error at all"),
    None
)]
#[case::unrelated_module(
    "emission_unrelated_failure",
    false,
    Some("Verifier failed outside the expected modules: plan_spec_agreement.rs"),
    None
)]
#[case::not_a_postcondition(
    "emission_parse_error",
    false,
    Some("Verifier failed with an error that was not a failed postcondition"),
    None
)]
#[case::unlocated_postcondition(
    "emission_unlocated_failure",
    false,
    Some("Verifier reported an error with no source location"),
    None
)]
#[case::coded_compiler_error(
    "emission_coded_error",
    false,
    Some("Verifier failed with an error that was not a failed postcondition"),
    None
)]
#[case::two_source_locations(
    "emission_double_location",
    false,
    Some("Verifier reported an error with more than one source location"),
    None
)]
#[case::clause_pin_missing(
    "emission_clause_pin_missing",
    false,
    Some("did not falsify the clause's contract"),
    None
)]
#[case::witness_pin_missing(
    "emission_witness_pin_missing",
    false,
    Some("did not falsify the clause's contract"),
    None
)]
#[case::results_line_missing(
    "emission_results_missing",
    false,
    Some("did not falsify the clause's contract"),
    None
)]
#[case::pin_in_wrong_block(
    "emission_pin_in_wrong_block",
    false,
    Some("did not falsify the clause's contract"),
    None
)]
fn emission_mutation_gate_requires_an_attributed_rejection(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
    #[case] expected_diagnostic: Option<&'static str>,
    #[case] expected_confirmation: Option<&'static str>,
) -> Result<()> {
    assert_gate_verdict(GateExpectation {
        target: "verus-emission-mutation",
        mode,
        should_succeed,
        diagnostic: expected_diagnostic,
        confirmation: expected_confirmation,
        proof_dir_marker: ".emission-mutation-",
    })
}

/// The blank-tag gate rejects only a failure it can attribute.
#[rstest]
#[case::witness_postcondition(
    "blank_tag_rejected",
    true,
    None,
    Some("confirmed the expected read-back rejection")
)]
#[case::intended_rejection_then_note(
    "blank_tag_trigger_note",
    true,
    None,
    Some("confirmed the expected read-back rejection")
)]
#[case::unexpected_success(
    "blank_tag_accepted",
    false,
    Some("Blank-tag mutation unexpectedly verified"),
    None
)]
#[case::runner_failure(
    "blank_tag_runner_failure",
    false,
    Some("Verifier reported no error at all"),
    None
)]
#[case::unrelated_module(
    "blank_tag_unrelated_failure",
    false,
    Some("Verifier failed outside the expected modules: plan_spec_emission.rs"),
    None
)]
#[case::not_a_postcondition(
    "blank_tag_precondition_failure",
    false,
    Some("Verifier failed with an error that was not a failed postcondition"),
    None
)]
#[case::unlocated_postcondition(
    "blank_tag_unlocated_failure",
    false,
    Some("Verifier reported an error with no source location"),
    None
)]
#[case::coded_compiler_error(
    "blank_tag_coded_error",
    false,
    Some("Verifier failed with an error that was not a failed postcondition"),
    None
)]
#[case::two_source_locations(
    "blank_tag_double_location",
    false,
    Some("Verifier reported an error with more than one source location"),
    None
)]
#[case::witness_pin_missing(
    "blank_tag_witness_pin_missing",
    false,
    Some("did not falsify the read-back witness"),
    None
)]
#[case::relation_pin_missing(
    "blank_tag_relation_pin_missing",
    false,
    Some("did not falsify the read-back witness"),
    None
)]
#[case::results_line_missing(
    "blank_tag_results_missing",
    false,
    Some("did not falsify the read-back witness"),
    None
)]
#[case::pin_in_wrong_block(
    "blank_tag_pin_in_wrong_block",
    false,
    Some("did not falsify the read-back witness"),
    None
)]
fn blank_tag_mutation_gate_requires_an_attributed_rejection(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
    #[case] expected_diagnostic: Option<&'static str>,
    #[case] expected_confirmation: Option<&'static str>,
) -> Result<()> {
    assert_gate_verdict(GateExpectation {
        target: "verus-blank-tag-mutation",
        mode,
        should_succeed,
        diagnostic: expected_diagnostic,
        confirmation: expected_confirmation,
        proof_dir_marker: ".blank-tag-mutation-",
    })
}

/// The marker-family gate rejects only the specification fault it pins.
///
/// This gate mutates the specification rather than production, so its shapes
/// are the ones that distinguish "the witness failed" from "something in the
/// transcript mentioned the witness". The intended rejection fails in three
/// modules — the specification's own lemma, the witness, and the production
/// closing body — and only the witness's block carries the pinned name.
#[rstest]
#[case::witness_rejected(
    "marker_rejected",
    true,
    None,
    Some("confirmed the expected witness rejection")
)]
#[case::unexpected_success(
    "marker_accepted",
    false,
    Some("Marker-family mutation unexpectedly verified"),
    None
)]
#[case::witness_pin_missing(
    "marker_witness_pin_missing",
    false,
    Some("did not falsify the marker witness"),
    None
)]
#[case::unrelated_module(
    "marker_unrelated_failure",
    false,
    Some("Verifier failed outside the expected modules: plan_spec_agreement.rs"),
    None
)]
fn marker_mutation_gate_requires_the_marker_witness(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
    #[case] expected_diagnostic: Option<&'static str>,
    #[case] expected_confirmation: Option<&'static str>,
) -> Result<()> {
    assert_gate_verdict(GateExpectation {
        target: "verus-marker-mutation",
        mode,
        should_succeed,
        diagnostic: expected_diagnostic,
        confirmation: expected_confirmation,
        proof_dir_marker: ".marker-mutation-",
    })
}

/// The fence gate reads its contract pin from the kernel's error block.
///
/// The production mutation fails in one module, so a transcript-wide search
/// would accept a second, unrelated error in that module as long as the
/// contract text appeared somewhere. The wrong-block shape carries the text in
/// a different error than the one the mutation produced.
#[rstest]
#[case::closing_rule_rejected(
    "fence_rejected",
    true,
    None,
    Some("confirmed the expected closing-rule rejection")
)]
#[case::unexpected_success(
    "fence_accepted",
    false,
    Some("Fence closing-rule mutation unexpectedly verified"),
    None
)]
#[case::pin_in_wrong_block(
    "fence_pin_in_wrong_block",
    false,
    Some("did not falsify the closing rule's contract"),
    None
)]
fn fence_mutation_gate_requires_the_kernel_contract(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
    #[case] expected_diagnostic: Option<&'static str>,
    #[case] expected_confirmation: Option<&'static str>,
) -> Result<()> {
    assert_gate_verdict(GateExpectation {
        target: "verus-fence-mutation",
        mode,
        should_succeed,
        diagnostic: expected_diagnostic,
        confirmation: expected_confirmation,
        proof_dir_marker: ".fence-mutation-",
    })
}

/// The compression gate reads its contract pin from the planner's error block.
#[rstest]
#[case::agendum_rejected(
    "compression_rejected",
    true,
    None,
    Some("confirmed the expected delimiter-agendum rejection")
)]
#[case::unexpected_success(
    "compression_accepted",
    false,
    Some("Compression-flag mutation unexpectedly verified"),
    None
)]
#[case::pin_in_wrong_block(
    "compression_pin_in_wrong_block",
    false,
    Some("did not falsify the delimiter agendum's contract"),
    None
)]
fn compression_mutation_gate_requires_the_planner_contract(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
    #[case] expected_diagnostic: Option<&'static str>,
    #[case] expected_confirmation: Option<&'static str>,
) -> Result<()> {
    assert_gate_verdict(GateExpectation {
        target: "verus-compression-mutation",
        mode,
        should_succeed,
        diagnostic: expected_diagnostic,
        confirmation: expected_confirmation,
        proof_dir_marker: ".compression-mutation-",
    })
}
