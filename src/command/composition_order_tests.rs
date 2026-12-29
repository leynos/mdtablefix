//! Observe enabled CLI stage invocations and check the composition inventory.
//!
//! The trace comes from the same orchestration used by the binary. The AWK
//! checker compares its inventory with that trace as well as checking ledger
//! coverage. A negative case swaps two observed stages without changing the
//! inventory or ledger.

#![cfg(unix)]

use std::cell::RefCell;

use assert_cmd::Command;
use predicates::str::contains;
use test_macros::traced_test;

use super::{FormatOpts, process_lines};

fn check_order(order: &str) -> assert_cmd::assert::Assert {
    Command::new("awk")
        .args([
            "-v",
            &format!("observed_order={order}"),
            "-f",
            concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/check-composition.awk"),
        ])
        .write_stdin(include_str!("../../docs/verification.md"))
        .assert()
}

#[traced_test]
#[test]
fn enabled_command_order_matches_composition_inventory() {
    let input = include_str!("../../tests/data/composition-witness.dat")
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let output = process_lines(
        &input,
        FormatOpts {
            wrap: true,
            renumber: true,
            breaks: true,
            ellipsis: true,
            fences: true,
            footnotes: true,
            code_emphasis: true,
            headings: true,
        },
    );
    assert!(
        !output.is_empty(),
        "the all-enabled command must produce output"
    );
    let observed = RefCell::new(Vec::new());
    logs_assert(|lines| {
        observed.replace(
            lines
                .iter()
                .filter_map(|line| line.split_once("composition_stage="))
                .filter_map(|(_, tail)| tail.split_whitespace().next())
                .map(|stage| stage.trim_matches('"').to_owned())
                .collect::<Vec<_>>(),
        );
        if observed.borrow().is_empty() {
            Err("expected stage events from the CLI pipeline".to_owned())
        } else {
            Ok(())
        }
    });
    let mut observed = observed.into_inner();
    check_order(&observed.join(" ")).success();
    assert!(
        observed.len() >= 2,
        "expected multiple transformation stages"
    );
    observed.swap(0, 1);
    check_order(&observed.join(" "))
        .failure()
        .code(1)
        .stderr(contains("observed execution order differs from inventory"));
}
