//! Unit tests for the line-ending policy, and for the rewrite boundary that
//! applies it.
//!
//! The policy is pure, so most of these tests drive `detect_line_ending` and
//! `count_line_endings` directly; the boundary tests drive a real rewrite and
//! assert what it reported and what it left alone — including the byte-order
//! mark and the terminator the document boundary normalizes.

use std::{fs, path::Path};

use proptest::prelude::*;
use rstest::rstest;
use tempfile::tempdir;
// Wrapper over `tracing_test::traced_test`; see `test_macros` for why.
use test_macros::traced_test;

use super::*;

/// Writes `input` to a temporary file, rewrites it with `rewrite_fn`, and
/// returns the file's bytes.
fn rewritten_bytes(input: &str, rewrite_fn: fn(&Path) -> std::io::Result<()>) -> Vec<u8> {
    let dir = tempdir().expect("create temporary directory");
    let file = dir.path().join("sample.md");
    fs::write(&file, input).expect("write fixture");
    rewrite_fn(&file).expect("rewrite fixture");
    fs::read(&file).expect("read rewritten fixture")
}

/// Reports whether one diagnostic line carries every field the rewrite
/// boundary is expected to emit.
///
/// Split from the assertion so the test reads as "the line found must be the
/// expected report" rather than as a five-clause guard whose failure message
/// has to name each field.
fn reports_expected_ending_fields(line: &str) -> bool {
    line.contains(r#"operation="rewrite""#)
        && line.contains("reported.md")
        && line.contains("crlf_count=3")
        && line.contains("lone_lf_count=0")
        && line.contains(r#"selected_ending="\r\n""#)
}

#[rstest]
#[case::no_line_endings("alpha", LineEnding::Lf)]
#[case::line_feeds_only("alpha\nbeta\n", LineEnding::Lf)]
#[case::carriage_returns_only("alpha\r\nbeta\r\n", LineEnding::Crlf)]
#[case::carriage_return_majority("alpha\r\nbeta\r\ngamma\n", LineEnding::Crlf)]
#[case::line_feed_majority("alpha\nbeta\ngamma\r\n", LineEnding::Lf)]
#[case::exact_tie("alpha\r\nbeta\n", LineEnding::Lf)]
fn detect_line_ending_selects_the_majority_style(#[case] text: &str, #[case] expected: LineEnding) {
    assert_eq!(detect_line_ending(text), expected);
}

#[test]
fn serialize_lines_uses_the_chosen_ending() {
    let lines = vec!["| A | B |".to_owned(), "| 1 | 2 |".to_owned()];
    assert_eq!(
        serialize_lines(&lines, LineEnding::Lf),
        "| A | B |\n| 1 | 2 |\n"
    );
    assert_eq!(
        serialize_lines(&lines, LineEnding::Crlf),
        "| A | B |\r\n| 1 | 2 |\r\n"
    );
    let actual = serialize_lines(&[], LineEnding::Crlf);
    assert!(actual.is_empty(), "unexpected: {actual:?}");
}

/// The counts behind a decision are available without restating the rule.
#[rstest]
#[case::no_line_endings("alpha", LineEnding::Lf, 0, 0)]
#[case::line_feeds_only("alpha\nbeta\n", LineEnding::Lf, 0, 2)]
#[case::carriage_returns_only("alpha\r\nbeta\r\n", LineEnding::Crlf, 2, 0)]
#[case::carriage_return_majority("alpha\r\nbeta\r\ngamma\n", LineEnding::Crlf, 2, 1)]
#[case::line_feed_majority("alpha\nbeta\ngamma\r\n", LineEnding::Lf, 1, 2)]
#[case::exact_tie("alpha\r\nbeta\n", LineEnding::Lf, 1, 1)]
fn count_line_endings_reports_the_vote(
    #[case] text: &str,
    #[case] ending: LineEnding,
    #[case] crlf_count: usize,
    #[case] lone_lf_count: usize,
) {
    assert_eq!(
        count_line_endings(text),
        LineEndingCounts {
            ending,
            crlf_count,
            lone_lf_count
        },
        "unexpected counts for {text:?}"
    );
}

/// Byte-exact rewrite cases: the input text, and the file bytes expected
/// after the rewrite.
///
/// Each case reflows a ragged table, so a passing case proves the output
/// was reformatted and not merely copied.
#[rstest]
#[case::rewrite_line_feeds(
    rewrite,
    "|A|B|\n|---|---|\n|1|2|\n",
    "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n"
)]
#[case::rewrite_carriage_returns(
    rewrite,
    "|A|B|\r\n|---|---|\r\n|1|2|\r\n",
    "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n"
)]
#[case::rewrite_carriage_return_majority(
    rewrite,
    "|A|B|\r\n|---|---|\r\n|1|2|\n",
    "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n"
)]
#[case::rewrite_line_feed_majority(
    rewrite,
    "|A|B|\n|---|---|\n|1|2|\r\n",
    "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n"
)]
#[case::rewrite_exact_tie(rewrite, "|A|B|\r\n|---|---|\n", "| A   | B   |\n| --- | --- |\n")]
#[case::rewrite_no_line_endings(rewrite, "Only prose", "Only prose\n")]
#[case::no_wrap_line_feeds(
    rewrite_no_wrap,
    "|A|B|\n|---|---|\n|1|2|\n",
    "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n"
)]
#[case::no_wrap_carriage_returns(
    rewrite_no_wrap,
    "|A|B|\r\n|---|---|\r\n|1|2|\r\n",
    "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n"
)]
#[case::no_wrap_carriage_return_majority(
    rewrite_no_wrap,
    "|A|B|\r\n|---|---|\r\n|1|2|\n",
    "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n"
)]
#[case::no_wrap_line_feed_majority(
    rewrite_no_wrap,
    "|A|B|\n|---|---|\n|1|2|\r\n",
    "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n"
)]
#[case::no_wrap_exact_tie(
    rewrite_no_wrap,
    "|A|B|\r\n|---|---|\n",
    "| A   | B   |\n| --- | --- |\n"
)]
#[case::no_wrap_no_line_endings(rewrite_no_wrap, "Only prose", "Only prose\n")]
fn rewrite_preserves_the_majority_line_ending(
    #[case] rewrite_fn: fn(&Path) -> std::io::Result<()>,
    #[case] input: &str,
    #[case] expected: &str,
) {
    assert_eq!(
        rewritten_bytes(input, rewrite_fn),
        expected.as_bytes(),
        "unexpected bytes for input {input:?}"
    );
}

proptest! {
    /// Compare the byte scanner with the native string operations at its boundary.
    #[test]
    fn boundary_decisions_agree_with_native_text(
        input in "[a-z界\\r\\n\\u{feff}]{0,96}",
    ) {
        let parsed = SourceDocument::parse(&input);
        let body = input.strip_prefix('\u{feff}').unwrap_or(&input);
        let pairs = body.matches("\r\n").count();
        let singles = body.matches('\n').count() - pairs;
        prop_assert_eq!(parsed.body(), body);
        prop_assert_eq!(parsed.counts().crlf_count, pairs);
        prop_assert_eq!(parsed.counts().lone_lf_count, singles);
        prop_assert_eq!(parsed.ending() == LineEnding::Crlf, pairs > singles);
    }

    /// Check the adapter on the proof domain, excluding terminal CR under LF.
    #[test]
    fn native_lines_recover_serialized_payloads(
        rows in prop::collection::vec("[a-z界\\r]{0,16}", 0..12),
        crlf in any::<bool>(),
    ) {
        prop_assume!(crlf || rows.iter().all(|row| !row.ends_with('\r')));
        let ending = if crlf { LineEnding::Crlf } else { LineEnding::Lf };
        let text = serialize_lines(&rows, ending);
        prop_assert_eq!(detect_line_ending(&text) == LineEnding::Crlf, crlf && !rows.is_empty());
        prop_assert_eq!(text.lines().collect::<Vec<_>>(), rows);
    }

    /// Any mixture of endings is rewritten to the majority style alone.
    #[test]
    fn rewrite_emits_only_the_majority_ending(
        endings in prop::collection::vec(prop_oneof![Just("\n"), Just("\r\n")], 2..8),
    ) {
        let rows = ["| A | B |", "|---|---|", "| 1 | 2 |", "| 3 | 4 |"];
        let mut input = String::new();
        for (index, ending) in endings.iter().enumerate() {
            input.push_str(rows[index % rows.len()]);
            input.push_str(ending);
        }

        let carriage_returns = endings.iter().filter(|ending| **ending == "\r\n").count();
        let expected = if carriage_returns * 2 > endings.len() { "\r\n" } else { "\n" };
        let output = String::from_utf8(rewritten_bytes(&input, rewrite))
            .expect("rewritten output is UTF-8");

        prop_assert!(
            output.starts_with("| A   | B   |"),
            "table was not reflowed: {output:?}"
        );
        prop_assert!(
            output.ends_with(expected),
            "output does not end with the majority ending: {output:?}"
        );
        let crlf_pairs = output.matches("\r\n").count();
        if expected == "\r\n" {
            prop_assert_eq!(
                output.matches('\n').count() - crlf_pairs,
                0,
                "CRLF output contains bare line feeds: {:?}",
                output
            );
        } else {
            prop_assert_eq!(crlf_pairs, 0, "LF output contains CRLF pairs: {:?}", output);
        }
    }
}

/// The majority rule stays a pure query: a caller can ask which ending a
/// document would select, and how one-sided the vote was, without emitting
/// diagnostics. Only the boundary that acts on the answer reports it.
#[test]
#[traced_test]
fn the_line_ending_queries_emit_nothing() {
    assert_eq!(detect_line_ending("alpha\r\nbeta\r\n"), LineEnding::Crlf);
    assert_eq!(count_line_endings("alpha\r\nbeta\r\n").crlf_count, 2);
    assert!(
        !logs_contain("selected the majority line ending"),
        "a pure query emitted a diagnostic event"
    );
}

/// The rewrite boundary reports the decision, with the counts behind it and
/// the file it rewrote, so a rewritten file's endings are traceable.
#[test]
#[traced_test]
fn rewrite_reports_the_selected_ending() {
    let dir = tempdir().expect("create temporary directory");
    let file = dir.path().join("reported.md");
    fs::write(&file, "|A|B|\r\n|---|---|\r\n|1|2|\r\n").expect("write fixture");
    rewrite(&file).expect("rewrite fixture");
    logs_assert(|lines| {
        let reported = lines
            .iter()
            .find(|line| line.contains("selected the majority line ending"));
        match reported {
            Some(line) if reports_expected_ending_fields(line) => Ok(()),
            _ => Err(format!("unexpected line-ending report: {lines:?}")),
        }
    });
}

/// `rewrite_with` hands its transform the document's body and writes the
/// result back through the boundary, so an identity transform is a byte-for-byte
/// round trip for every shape whose endings are already uniform and which ends
/// with a terminator.
///
/// The `no_final_newline` case is the deliberate exception, and it is why the
/// expectation is a case value rather than the input repeated by fiat: a
/// non-empty document that does not end with a terminator gains one. That is
/// the formatter's contract, not a defect here — ADR 0007's "unterminated
/// non-empty file gains one terminator", and the users' guide's "is
/// unterminated gains a terminator and is reported as drift, as `+1 -1`" — so
/// asserting byte-identity there would pin the wrong contract.
///
/// This is the only test that reaches the boundary with no content transform in
/// the way, which is what lets it speak about the mark, the endings, and the
/// terminator rather than about a transform's output.
#[rstest]
#[case::crlf("|A|B|\r\n|1|2|\r\n", "|A|B|\r\n|1|2|\r\n")]
#[case::byte_order_mark("\u{FEFF}|A|B|\n|1|2|\n", "\u{FEFF}|A|B|\n|1|2|\n")]
#[case::no_final_newline("|A|B|\n|1|2|", "|A|B|\n|1|2|\n")]
fn rewrite_with_identity_transform_restores_the_document_boundary(
    #[case] input: &str,
    #[case] expected: &str,
) {
    let dir = tempdir().expect("temporary directory");
    let file = dir.path().join("identity.md");
    fs::write(&file, input).expect("write fixture");

    rewrite_with(&file, "identity", |lines: &[String]| lines.to_vec())
        .expect("rewrite with an identity transform");

    assert_eq!(
        fs::read(&file).expect("read result"),
        expected.as_bytes(),
        "an identity transform must change nothing but what the boundary normalizes"
    );
}
