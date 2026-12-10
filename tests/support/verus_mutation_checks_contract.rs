//! The two contract gates' attribution shapes.
//!
//! `verus-emission-mutation` and `verus-blank-tag-mutation` share one gate
//! body, so they share one table: a row names the target and the transcript
//! mode, and the verdict machinery in the parent does the rest. Only the two
//! intended rejections may succeed, and the second exists because a
//! trigger-suggestion note's own location is not a second location of the
//! error above it.

use anyhow::Result;
use rstest::rstest;

use super::{GateExpectation, assert_gate_verdict};

/// Both contract gates accept only the rejection they pin.
#[rstest]
#[case::emission_consumer_and_witness(GateExpectation { target: "verus-emission-mutation", mode: "emission_rejected", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected read-back rejection"), proof_dir_marker: ".emission-mutation-" })]
#[case::emission_rejection_then_note(GateExpectation { target: "verus-emission-mutation", mode: "emission_trigger_note", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected read-back rejection"), proof_dir_marker: ".emission-mutation-" })]
#[case::emission_unexpected_success(GateExpectation { target: "verus-emission-mutation", mode: "emission_accepted", should_succeed: false, diagnostic: Some("Normalized-emission mutation unexpectedly verified"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_runner_failure(GateExpectation { target: "verus-emission-mutation", mode: "emission_runner_failure", should_succeed: false, diagnostic: Some("Verifier reported no error at all"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_unrelated_module(GateExpectation { target: "verus-emission-mutation", mode: "emission_unrelated_failure", should_succeed: false, diagnostic: Some("Verifier failed outside the expected modules: plan_spec_agreement.rs"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_not_a_postcondition(GateExpectation { target: "verus-emission-mutation", mode: "emission_parse_error", should_succeed: false, diagnostic: Some("Verifier failed with an error that was not a failed postcondition"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_unlocated_postcondition(GateExpectation { target: "verus-emission-mutation", mode: "emission_unlocated_failure", should_succeed: false, diagnostic: Some("Verifier reported an error with no source location"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_coded_compiler_error(GateExpectation { target: "verus-emission-mutation", mode: "emission_coded_error", should_succeed: false, diagnostic: Some("Verifier failed with an error that was not a failed postcondition"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_two_source_locations(GateExpectation { target: "verus-emission-mutation", mode: "emission_double_location", should_succeed: false, diagnostic: Some("Verifier reported an error with more than one source location"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_clause_pin_missing(GateExpectation { target: "verus-emission-mutation", mode: "emission_clause_pin_missing", should_succeed: false, diagnostic: Some("did not falsify the clause's contract"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_witness_pin_missing(GateExpectation { target: "verus-emission-mutation", mode: "emission_witness_pin_missing", should_succeed: false, diagnostic: Some("did not falsify the clause's contract"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_results_line_missing(GateExpectation { target: "verus-emission-mutation", mode: "emission_results_missing", should_succeed: false, diagnostic: Some("did not falsify the clause's contract"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::emission_pin_in_wrong_block(GateExpectation { target: "verus-emission-mutation", mode: "emission_pin_in_wrong_block", should_succeed: false, diagnostic: Some("did not falsify the clause's contract"), confirmation: None, proof_dir_marker: ".emission-mutation-" })]
#[case::blank_tag_witness_postcondition(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_rejected", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected read-back rejection"), proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_rejection_then_note(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_trigger_note", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected read-back rejection"), proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_unexpected_success(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_accepted", should_succeed: false, diagnostic: Some("Blank-tag mutation unexpectedly verified"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_runner_failure(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_runner_failure", should_succeed: false, diagnostic: Some("Verifier reported no error at all"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_unrelated_module(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_unrelated_failure", should_succeed: false, diagnostic: Some("Verifier failed outside the expected modules: plan_spec_emission.rs"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_not_a_postcondition(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_precondition_failure", should_succeed: false, diagnostic: Some("Verifier failed with an error that was not a failed postcondition"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_unlocated_postcondition(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_unlocated_failure", should_succeed: false, diagnostic: Some("Verifier reported an error with no source location"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_coded_compiler_error(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_coded_error", should_succeed: false, diagnostic: Some("Verifier failed with an error that was not a failed postcondition"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_two_source_locations(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_double_location", should_succeed: false, diagnostic: Some("Verifier reported an error with more than one source location"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_witness_pin_missing(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_witness_pin_missing", should_succeed: false, diagnostic: Some("did not falsify the read-back witness"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_relation_pin_missing(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_relation_pin_missing", should_succeed: false, diagnostic: Some("did not falsify the read-back witness"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_results_line_missing(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_results_missing", should_succeed: false, diagnostic: Some("did not falsify the read-back witness"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
#[case::blank_tag_pin_in_wrong_block(GateExpectation { target: "verus-blank-tag-mutation", mode: "blank_tag_pin_in_wrong_block", should_succeed: false, diagnostic: Some("did not falsify the read-back witness"), confirmation: None, proof_dir_marker: ".blank-tag-mutation-" })]
fn contract_gate_accepts_only_its_intended_rejection(
    #[case] expectation: GateExpectation,
) -> Result<()> {
    assert_gate_verdict(expectation)
}
