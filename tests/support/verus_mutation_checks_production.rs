//! The fence, compression, and marker gates' attribution shapes.
//!
//! These three gates each mutate a different layer — the production closing
//! body, the production planner, and the specification itself — so their
//! tables stay together and apart from the contract gates' shared body. Each
//! has a wrong-block shape: the pinned string appears in a second error block,
//! which a transcript-wide search would accept and the block-bound check
//! refuses.

use anyhow::Result;
use rstest::rstest;

use super::{GateExpectation, assert_gate_verdict};

/// Each production and specification gate accepts only its pinned rejection.
#[rstest]
#[case::fence_closing_rule_rejected(GateExpectation { target: "verus-fence-mutation", mode: "fence_rejected", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected closing-rule rejection"), proof_dir_marker: ".fence-mutation-" })]
#[case::fence_unexpected_success(GateExpectation { target: "verus-fence-mutation", mode: "fence_accepted", should_succeed: false, diagnostic: Some("Fence closing-rule mutation unexpectedly verified"), confirmation: None, proof_dir_marker: ".fence-mutation-" })]
#[case::fence_pin_in_wrong_block(GateExpectation { target: "verus-fence-mutation", mode: "fence_pin_in_wrong_block", should_succeed: false, diagnostic: Some("did not falsify the closing rule's contract"), confirmation: None, proof_dir_marker: ".fence-mutation-" })]
#[case::compression_agendum_rejected(GateExpectation { target: "verus-compression-mutation", mode: "compression_rejected", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected delimiter-agendum rejection"), proof_dir_marker: ".compression-mutation-" })]
#[case::compression_unexpected_success(GateExpectation { target: "verus-compression-mutation", mode: "compression_accepted", should_succeed: false, diagnostic: Some("Compression-flag mutation unexpectedly verified"), confirmation: None, proof_dir_marker: ".compression-mutation-" })]
#[case::compression_pin_in_wrong_block(GateExpectation { target: "verus-compression-mutation", mode: "compression_pin_in_wrong_block", should_succeed: false, diagnostic: Some("did not falsify the delimiter agendum's contract"), confirmation: None, proof_dir_marker: ".compression-mutation-" })]
#[case::marker_witness_rejected(GateExpectation { target: "verus-marker-mutation", mode: "marker_rejected", should_succeed: true, diagnostic: None, confirmation: Some("confirmed the expected witness rejection"), proof_dir_marker: ".marker-mutation-" })]
#[case::marker_unexpected_success(GateExpectation { target: "verus-marker-mutation", mode: "marker_accepted", should_succeed: false, diagnostic: Some("Marker-family mutation unexpectedly verified"), confirmation: None, proof_dir_marker: ".marker-mutation-" })]
#[case::marker_witness_pin_missing(GateExpectation { target: "verus-marker-mutation", mode: "marker_witness_pin_missing", should_succeed: false, diagnostic: Some("did not falsify the marker witness"), confirmation: None, proof_dir_marker: ".marker-mutation-" })]
#[case::marker_unrelated_module(GateExpectation { target: "verus-marker-mutation", mode: "marker_unrelated_failure", should_succeed: false, diagnostic: Some("Verifier failed outside the expected modules: plan_spec_agreement.rs"), confirmation: None, proof_dir_marker: ".marker-mutation-" })]
fn production_gate_accepts_only_its_pinned_rejection(
    #[case] expectation: GateExpectation,
) -> Result<()> {
    assert_gate_verdict(expectation)
}
