//! Indexed backtick closure, fallback and equivalence to the single-span scanner.

use proptest::prelude::*;
use rstest::rstest;

use super::BacktickSearch;
use crate::wrap::tokenize::{
    scanning::{has_odd_backslash_escape_bytes, position_after_close, scan_while},
    segment_inline,
};

#[rstest]
#[case(8)]
#[case(32)]
#[case(64)]
fn differing_unmatched_lengths_share_one_index(#[case] count: usize) {
    let mut tokens = Vec::new();
    for length in 1..=count {
        tokens.push("`".repeat(length));
        tokens.push("å".to_owned());
    }
    let text = tokens.concat();
    let mut search = BacktickSearch::default();
    let mut start = 0;
    for length in 1..=count {
        let after = start + length;
        let end = search.close(&text, after, length).unwrap_or(after);
        assert_eq!(end, start + length, "only the opener should be consumed");
        start = end + 'å'.len_utf8();
    }
    assert_eq!(
        search.indexed_bytes,
        text.len() - 1,
        "only the suffix after the first opener should be indexed",
    );
    assert_eq!(
        segment_inline(&text),
        tokens,
        "fallback changed token boundaries"
    );
}

#[rstest]
#[case::exact("`a``b`", "`a``b`")]
#[case::escaped_only(r"`a\`", r"`a\`")]
#[case::last_escaped(r"`a\` b\` c", r"`a\` b\`")]
#[case::literal_wins(r"`a\` b` c", r"`a\` b`")]
#[case::escaped_wins(r"`a\` b` c\`", r"`a\`")]
fn chooses_exact_close(#[case] text: &str, #[case] first: &str) {
    let tokens = segment_inline(text);
    assert_eq!(
        tokens.first().map(String::as_str),
        Some(first),
        "unexpected closing fence in {text:?}",
    );
}

proptest! {
    #[test]
    fn indexed_spans_match_independent_scans(
        chars in prop::collection::vec(
            prop_oneof![Just('`'), Just('\\'), Just('å'), Just(' ')],
            0..128,
        ),
    ) {
        let text: String = chars.into_iter().collect();
        let mut search = BacktickSearch::default();
        let mut cursor = 0;
        while let Some(offset) = text[cursor..].find('`') {
            let start = cursor + offset;
            if has_odd_backslash_escape_bytes(text.as_bytes(), start) {
                cursor = start + 1;
                continue;
            }
            let after = scan_while(&text, start, |ch| ch == '`');
            let expected = position_after_close(&text, after, after - start).unwrap_or(after);
            cursor = search.close(&text, after, after - start).unwrap_or(after);
            prop_assert_eq!(cursor, expected);
        }
        prop_assert!(search.indexed_bytes <= text.len());
    }
}

/// Enumerate scalar boundaries independently of the production byte loops.
fn oracle(text: &str, from: usize) -> Vec<super::Run> {
    text.char_indices()
        .filter(|&(i, ch)| i >= from && ch == '`' && !text[..i].ends_with('`'))
        .map(|(start, _)| {
            let slashes = text[..start]
                .chars()
                .rev()
                .take_while(|&ch| ch == '\\')
                .count();
            let width = text[start..].chars().take_while(|&ch| ch == '`').count();
            super::Run {
                start,
                end: start + width,
                is_escaped: !slashes.is_multiple_of(2),
            }
        })
        .collect()
}

proptest! {
    #[test]
    fn maximal_runs_match_oracle_at_every_split(
        chars in prop::collection::vec(
            prop_oneof![Just('`'), Just('\\'), Just('界'), Just(' '), any::<char>()],
            0..28,
        ),
    ) {
        let text: String = chars.into_iter().collect();
        for split in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
            let actual: Vec<_> = super::runs(&text, split).collect();
            prop_assert_eq!(actual, oracle(&text, split));
        }
    }

    #[test]
    fn completed_continuations_resolve_at_all_payload_splits(
        payload in "[a-zé界 ]{1,32}",
        width in 1usize..5,
    ) {
        use crate::wrap::tokenize::{parse_open_code_span, scan_continuation_span_state};

        let fence = "`".repeat(width);
        let text = format!("{fence}{payload}{fence}");
        prop_assert_eq!(parse_open_code_span(&text), None);
        for split in (0..=payload.len()).filter(|&i| payload.is_char_boundary(i)) {
            let (left, right) = text.split_at(width + split);
            prop_assert_eq!(parse_open_code_span(left), Some((width, &payload[..split])));
            prop_assert_eq!(scan_continuation_span_state(right, width), None);
        }
    }
}

/// Compare total suffix bytes inspected by forward and indexed searches.
/// These workloads contain no ambiguous escaped closes, so a forward search
/// ends exactly at the chosen close, or at line end on exhaustion.
#[rstest]
#[case::short("See `name` here.".to_owned(), (5, 11))]
#[case::prose("Read `name` and [link](url). ".repeat(128), (640, 3_706))]
#[case::long(format!("`{}`", "\\".repeat(16_384)), (16_385, 16_385))]
#[case::mixed((1..=128).map(|n| "`".repeat(n)).collect::<Vec<_>>().join("x"), (707_136, 8_382))]
fn closing_search_work(#[case] text: String, #[case] expected: (usize, usize)) {
    let text = text.as_str();
    let mut forward_bytes = 0;
    let forward: Vec<_> = super::candidates(text, |after, width| {
        let result = position_after_close(text, after, width);
        forward_bytes += result.unwrap_or(text.len()) - after;
        result
    })
    .collect();
    let mut search = BacktickSearch::default();
    let indexed: Vec<_> =
        super::candidates(text, |after, width| search.close(text, after, width)).collect();
    assert_eq!(indexed, forward, "candidate spans must agree");
    assert_eq!(
        (forward_bytes, search.indexed_bytes),
        expected,
        "unexpected suffix coverage for {} source bytes",
        text.len(),
    );
}
