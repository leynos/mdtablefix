//! Direct coverage for the definition-block reordering helpers in
//! [`super`](super). Production bounds come from the definition range found
//! over the same source slice, and rewrite plans come from scanning that
//! slice. The invalid-range case below therefore tests the helper contract
//! with synthetic input rather than a caller-reachable range.

use proptest::prelude::*;
use rstest::rstest;

use super::{DefinitionLine, reorder_definition_block};

fn strings(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }

#[test]
fn reorder_definition_block_sorts_segments_by_new_number() {
    let mut lines = strings(&[
        "## Footnotes",
        "",
        "[^7]: Second",
        "    continuation",
        "",
        "[^3]: First",
    ]);
    let definitions = vec![
        DefinitionLine {
            index: 2,
            new_number: 2,
            line: "[^2]: Second".to_owned(),
        },
        DefinitionLine {
            index: 5,
            new_number: 1,
            line: "[^1]: First".to_owned(),
        },
    ];

    let outcome = reorder_definition_block(&mut lines, 0, 6, &definitions);

    assert_eq!(outcome, Some(true), "the two definitions must be reordered");
    assert_eq!(
        lines,
        strings(&[
            "## Footnotes",
            "",
            "[^1]: First",
            "",
            "[^2]: Second",
            "    continuation",
        ])
    );
}

#[rstest]
#[case::past_input_end(0, usize::MAX)]
fn reorder_definition_block_reports_invalid_ranges(#[case] start: usize, #[case] end: usize) {
    let mut lines = strings(&["## Footnotes", "[^7]: Second", "[^3]: First"]);
    let original = lines.clone();
    let definitions = vec![
        DefinitionLine {
            index: 1,
            new_number: 2,
            line: "[^2]: Second".to_owned(),
        },
        DefinitionLine {
            index: 2,
            new_number: 1,
            line: "[^1]: First".to_owned(),
        },
    ];

    let outcome = reorder_definition_block(&mut lines, start, end, &definitions);

    assert_eq!(outcome, None, "an invalid block range must be reported");
    assert_eq!(
        lines, original,
        "an invalid definition range must leave the block unchanged"
    );
}

proptest! {
    #[test]
    fn reorder_definition_block_orders_generated_definition_mappings(
        numbers in proptest::collection::vec(1usize..=20, 2..=8),
    ) {
        let mut lines = vec!["## Footnotes".to_owned(), String::new()];
        let mut definitions = Vec::new();
        for (offset, number) in numbers.iter().enumerate() {
            let index = lines.len();
            lines.push(format!("[^{number}]: Body {offset}"));
            definitions.push(DefinitionLine {
                index,
                new_number: *number,
                line: format!("[^{number}]: Body {offset}"),
            });
        }

        let outcome = reorder_definition_block(&mut lines, 0, definitions.len() + 2, &definitions);

        let emitted_numbers = lines
            .iter()
            .filter_map(|line| line.strip_prefix("[^"))
            .filter_map(|rest| rest.split("]:").next())
            .filter_map(|number| number.parse::<usize>().ok())
            .collect::<Vec<_>>();
        let mut expected_numbers = numbers;
        expected_numbers.sort_unstable();
        prop_assert_eq!(
            outcome,
            Some(true),
            "multiple definition segments should produce a reorder outcome"
        );
        prop_assert_eq!(
            emitted_numbers,
            expected_numbers,
            "each generated definition must appear once in ascending number order"
        );
    }

    #[test]
    fn reorder_definition_block_reports_invalid_ranges_without_mutating_input(
        start in any::<usize>(),
        end in any::<usize>(),
        definitions in proptest::collection::vec(
            (any::<usize>(), 1usize..=30, any::<String>()),
            0..=8,
        ),
    ) {
        let mut lines = strings(&["## Footnotes", "[^7]: Second", "[^3]: First"]);
        let original = lines.clone();
        let definitions = definitions
            .into_iter()
            .map(|(index, new_number, line)| DefinitionLine {
                index,
                new_number,
                line,
            })
            .collect::<Vec<_>>();

        let outcome = reorder_definition_block(&mut lines, start, end, &definitions);
        if start > end || end > original.len() {
            prop_assert_eq!(outcome, None, "invalid ranges must be reported explicitly");
            prop_assert_eq!(
                lines,
                original,
                "an invalid range must leave the entire input unchanged"
            );
        }
    }
}
