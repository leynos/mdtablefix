//! Unit tests for footnote renumbering helpers.
//!
//! These cases exercise the private numeric-candidate parsing and renumbering
//! helpers directly so the behaviour stays covered without bloating the main
//! module file.

use std::collections::HashMap;

use rstest::rstest;
use test_macros::traced_test;

use super::{
    apply_mapping_to_lines,
    footnote_definition_block_range,
    numeric_candidate_from_line,
    renumber_labels,
    reorder_footnotes,
    rewrite_refs_in_segment,
};

fn strings(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }

/// Runs both halves of the scan the way the pipeline does.
///
/// The caller normally places the measuring passes between them, with
/// `convert_block` settling the trailing list on the way back; for these cases
/// the two halves back to back are the whole of the behaviour under test.
fn renumber_and_reorder(lines: &mut [String]) {
    renumber_labels(lines);
    reorder_footnotes(lines);
}

#[rstest]
#[case("7.")]
#[case("7:")]
fn malformed_numeric_candidate_line_is_ignored(#[case] line: &str) {
    assert!(
        numeric_candidate_from_line(line, 0).is_none(),
        "offending line: {line:?}"
    );
}

#[rstest]
#[case::existing_definition(
    strings(&["Reference.[^7]", "", "[^7]: Existing definition"]),
    strings(&["Reference.[^1]", "", "[^1]: Existing definition"]),
)]
#[case::numeric_candidate(
    strings(&["Reference.[^7]", "", "7. Legacy footnote"]),
    strings(&["Reference.[^1]", "", "[^1]: Legacy footnote"]),
)]
fn renumber_footnotes_rewrites_definitions(
    #[case] mut input: Vec<String>,
    #[case] expected: Vec<String>,
) {
    renumber_and_reorder(&mut input);
    assert_eq!(input, expected);
}

#[rstest]
#[case::mismatched_markers(
    strings(&[
        "First reference[^7].",
        "```",
        "~~~",
        "Fenced reference[^8].",
        "```",
        "Second reference[^8].",
        "[^7]: First definition",
        "[^8]: Second definition",
    ]),
)]
#[case::shorter_interior_fence(
    strings(&[
        "First reference[^7].",
        "````",
        "```",
        "Fenced reference[^8].",
        "````",
        "Second reference[^8].",
        "[^7]: First definition",
        "[^8]: Second definition",
    ]),
)]
#[case::info_string_closer(
    strings(&[
        "First reference[^7].",
        "```rust",
        "```not-a-closer",
        "Fenced reference[^8].",
        "```",
        "Second reference[^8].",
        "[^7]: First definition",
        "[^8]: Second definition",
    ]),
)]
fn renumber_footnotes_preserves_references_in_shared_fence_regions(#[case] mut input: Vec<String>) {
    let expected = strings(&[
        "First reference[^1].",
        input[1].as_str(),
        input[2].as_str(),
        "Fenced reference[^8].",
        input[4].as_str(),
        "Second reference[^2].",
        "[^1]: First definition",
        "[^2]: Second definition",
    ]);

    renumber_and_reorder(&mut input);

    assert_eq!(input, expected);
}

#[test]
fn renumber_footnotes_rewrites_prose_after_blockquote_fence_depth_exit() {
    let mut input = strings(&[
        "> ```rust",
        "> Fenced reference[^8].",
        "Prose reference[^7].",
        "[^7]: Prose definition",
    ]);
    let expected = strings(&[
        "> ```rust",
        "> Fenced reference[^8].",
        "Prose reference[^1].",
        "[^1]: Prose definition",
    ]);

    renumber_and_reorder(&mut input);

    assert_eq!(input, expected);
}

#[test]
fn footnote_definition_block_range_skips_leading_continuation_text() {
    let lines = strings(&[
        "Ordinary prose",
        "    orphan continuation",
        "[^1]: First definition",
        "    continued definition",
        "[^2]: Second definition",
    ]);

    assert_eq!(
        footnote_definition_block_range(&lines),
        Some((2, 5)),
        "the range should begin at the first definition after prefix text"
    );
}

#[test]
fn footnote_definition_block_range_rejects_a_continuation_without_definitions() {
    let lines = strings(&["Ordinary prose", "    orphan continuation"]);

    assert_eq!(
        footnote_definition_block_range(&lines),
        None,
        "a trailing continuation without a definition is not a definition block"
    );
}

#[traced_test]
#[test]
fn missing_definition_flags_do_not_skip_reference_rewriting() {
    let mut lines = strings(&["private note text.[^7]"]);
    let mapping = HashMap::from([(7, 1)]);

    apply_mapping_to_lines(&mut lines, &mapping, &[]);

    assert_eq!(
        lines,
        strings(&["private note text.[^1]"]),
        "a missing definition flag must leave the line eligible for rewriting"
    );
    assert!(
        logs_contain("definition bitmap length mismatch"),
        "a short definition bitmap must emit a debug event"
    );
    assert!(
        logs_contain("lines=1"),
        "the event must report the input line count"
    );
    assert!(
        logs_contain("definition_flags=0"),
        "the event must report the bitmap length"
    );
    assert!(
        !logs_contain("private note text"),
        "the event must not expose source content"
    );
}

mod guarded_access_properties {
    //! Broad input coverage for guarded footnote renumbering helpers.

    use std::collections::HashMap;

    use proptest::prelude::*;

    use super::{
        super::parse_definition,
        footnote_definition_block_range,
        rewrite_refs_in_segment,
    };

    proptest! {
        #[test]
        fn reference_rewriting_preserves_arbitrary_text_without_targets(
            text in any::<String>(),
        ) {
            let actual = rewrite_refs_in_segment(&text, &HashMap::new());
            prop_assert_eq!(
                actual,
                text,
                "unmapped references and all other Unicode text must remain unchanged"
            );
        }

        #[test]
        fn definition_ranges_start_at_a_definition_and_stay_in_bounds(
            lines in proptest::collection::vec(any::<String>(), 0..=24),
        ) {
            if let Some((start, end)) = footnote_definition_block_range(&lines) {
                prop_assert!(start < end, "a returned block must be non-empty");
                prop_assert!(end <= lines.len(), "the block end must stay in the input");
                prop_assert!(
                    parse_definition(&lines[start]).is_some(),
                    "the first returned line must be a definition header"
                );
                prop_assert!(
                    lines[start..end].iter().any(|line| parse_definition(line).is_some()),
                    "a returned block must contain a definition"
                );
            }
        }
    }
}

mod proptest_tests {
    //! Property tests for footnote renumbering.
    //!
    //! These cases use `proptest` and `Regex` to generate reference and
    //! definition sets, then verify that renumbering preserves fenced content
    //! while assigning sequential footnote numbers.

    use proptest::prelude::*;
    use regex::Regex;

    use super::renumber_and_reorder;

    /// Distinct numbers in first-appearance order.
    fn unique_in_order(numbers: &[usize]) -> Vec<usize> {
        let mut seen = Vec::new();
        for &n in numbers {
            if !seen.contains(&n) {
                seen.push(n);
            }
        }
        seen
    }

    proptest! {
        #[test]
        fn renumber_footnotes_assigns_sequential_numbers_and_preserves_fenced_refs(
            numbers in proptest::collection::vec(1usize..=20, 1..=10),
        ) {
            let unique = unique_in_order(&numbers);

            // Layout: refs, blank, fenced block (unchanged ref), blank, definitions.
            let mut input: Vec<String> = Vec::new();
            for &n in &numbers {
                input.push(format!("Reference[^{n}]."));
            }
            input.push(String::new());
            // Use a footnote number that cannot collide with any generated value
            // (we only generate 1..=20) so any rewrite of this line would be
            // obviously wrong.
            let fenced_reference = "inside [^999] fence".to_owned();
            input.push("```".to_owned());
            input.push(fenced_reference.clone());
            input.push("```".to_owned());
            input.push(String::new());
            let definitions_start = input.len();
            for &n in &unique {
                input.push(format!("[^{n}]: Body for {n}"));
            }

            renumber_and_reorder(&mut input);

            // 1. References in non-fenced text map to their definition's new number.
            let mapping: std::collections::HashMap<usize, usize> = unique
                .iter()
                .enumerate()
                .map(|(i, &n)| (n, i + 1))
                .collect();
            for (i, &n) in numbers.iter().enumerate() {
                let new_number = mapping[&n];
                prop_assert_eq!(input[i].clone(), format!("Reference[^{new_number}]."));
            }

            // 2. Fenced block is untouched, including its embedded `[^999]` ref.
            let fence_idx = numbers.len() + 1;
            prop_assert_eq!(input[fence_idx].clone(), "```".to_owned());
            prop_assert_eq!(input[fence_idx + 1].clone(), fenced_reference);
            prop_assert_eq!(input[fence_idx + 2].clone(), "```".to_owned());

            // 3. Definitions are consecutively numbered 1..=unique.len() with no gaps.
            let header_re = Regex::new(r"^\[\^(\d+)\]:").expect("header regex compiles");
            let mut seen_numbers: Vec<usize> = input[definitions_start..]
                .iter()
                .filter_map(|line| {
                    header_re.captures(line).and_then(|c| c.get(1)?.as_str().parse().ok())
                })
                .collect();
            seen_numbers.sort_unstable();
            let expected_numbers: Vec<usize> = (1..=unique.len()).collect();
            prop_assert_eq!(seen_numbers, expected_numbers);
        }
    }
}
