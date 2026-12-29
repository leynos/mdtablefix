//! Check that the composition ledger rejects incomplete or ambiguous evidence.

#![cfg(unix)]

use assert_cmd::Command;
use predicates::str::contains;
use rstest::rstest;

const LEDGER: &str = include_str!("../docs/verification.md");

fn check(input: &str) -> assert_cmd::assert::Assert {
    Command::new("awk")
        .args([
            "-f",
            concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/check-composition.awk"),
        ])
        .write_stdin(input)
        .assert()
}

#[rstest]
#[case("", "missing pair")]
#[case("duplicate", "duplicate pair")]
#[case("assumed", "missing evidence or named contract")]
#[case("skipped", "invalid status")]
fn rejects_broken_preservation_row(#[case] change: &str, #[case] diagnostic: &str) {
    check(LEDGER).success();
    let row = LEDGER
        .lines()
        .find(|line| {
            let mut cells = line.split('|').skip(1).map(str::trim);
            cells.next() == Some("`normalize_fences`") && cells.next() == Some("`wrap_text`")
        })
        .expect("the ledger must include fence preservation through wrapping");
    let replacement = match change {
        "" => String::new(),
        "duplicate" => format!("{row}\n{row}\n"),
        status => format!("| normalize_fences | wrap_text | {status} | #486 |\n"),
    };
    let broken = LEDGER.replace(&format!("{row}\n"), &replacement);
    check(&broken)
        .failure()
        .code(1)
        .stderr(contains(diagnostic));
}
