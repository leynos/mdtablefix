//! Unit tests for ordered list renumbering.
//!
//! These tests cover the parent module's parsing helpers, state
//! transitions, and public renumbering behaviour.

use super::{containment::Interrupt, *};

#[test]
fn parse_numbered_parts() {
    let line = "  12. item";
    assert_eq!(parse_numbered(line), Some((2, "  ", " ", "item")));
}

#[test]
fn parse_numbered_with_tab() {
    let line = "	1.	foo";
    assert_eq!(parse_numbered(line), Some((4, "	", "	", "foo")));
}

#[test]
fn an_uncontained_parent_ends_its_shallower_child() {
    let input = owned(&[
        "1.    outer",
        " 1. inner",
        "",
        "    sibling",
        "",
        "9. again",
    ]);
    let output = renumber_lists(&input);
    assert_eq!(
        output.last().map(String::as_str),
        Some("1. again"),
        "column four fits the child but falls short of its parent at six"
    );
}

#[rstest::rstest]
#[case(2, " ", 3)]
#[case(10, " ", 4)]
#[case(2, "\t", 4)]
#[case(10, "     ", 4)]
fn emitted_content_column(#[case] number: usize, #[case] sep: &str, #[case] expected: usize) {
    assert_eq!(
        containment::item_column(0, number, sep.as_bytes()),
        expected,
        "wrong column after {number}.{sep:?}"
    );
}

#[test]
fn leading_width_counts_scalars_and_full_tabs() {
    assert_eq!(
        leading_indent(" \t\u{2003}# heading"),
        6,
        "a tab contributes four columns"
    );
}

#[rstest::rstest]
#[case("> # heading", Kind::Interrupt(Interrupt::Quote))]
#[case("- item", Kind::Interrupt(Interrupt::Bullet))]
#[case("<div>", Kind::Interrupt(Interrupt::Html))]
#[case("| abc |", Kind::Table)]
#[case("text", Kind::Paragraph)]
#[case("# heading", Kind::Heading)]
#[case("---", Kind::Break)]
fn classifies_relative_block_at_source_column(#[case] text: &str, #[case] kind: Kind) {
    let line = format!("\t{text}");
    let mut state = ListState::default();
    let _ = state.next_number(0, "  ", "outer");
    let block = state.recognise_block(&line);
    assert_eq!(block, Block { column: 4, kind }, "wrong event for {line:?}");
}

#[rstest::rstest]
#[case(&["text", "12. Evidence"], "12. Evidence")]
#[case(&["text", "1. b"], "1. b")]
#[case(&["1. a", "   2. b"], "   2. b")]
#[case(&["1. a", "5. b"], "2. b")]
#[case(&["1. a", "   1. b", "5. c"], "2. c")]
fn preserves_numbered_candidates(#[case] input: &[&str], #[case] last: &str) {
    let output = renumber_lists(&owned(input));
    assert_eq!(
        output.last().map(String::as_str),
        Some(last),
        "wrong classification for {input:?}"
    );
    assert_eq!(
        renumber_lists(&output),
        output,
        "itemhood changed on a second pass"
    );
}

#[rstest::rstest]
#[case("0. zero")]
#[case("1.no separator")]
#[case("1) parenthesis")]
#[case("١. non-ASCII digit")]
#[case("123")]
fn rejects_incomplete_or_unsupported_markers(#[case] line: &str) {
    assert!(
        parse_numbered(line).is_none(),
        "unexpected item for {line:?}"
    );
}

#[test]
fn scans_long_marker_and_preserves_unicode_whitespace() {
    let line = format!("\u{2003}{}.\u{a0}text", "9".repeat(80));
    let out = renumber_lists(&[line]);
    assert_eq!(
        out,
        ["\u{2003}1.\u{a0}text"],
        "only the decimal marker may change"
    );
}

#[rstest::rstest]
#[case(1)]
#[case(9)]
#[case(10)]
#[case(100)]
#[case(usize::MAX)]
fn decimal_marker_matches_display(#[case] n: usize) {
    let bytes = marker::render_marker(n);
    assert_eq!(
        bytes,
        format!("{n}.").as_bytes(),
        "invalid decimal marker for {n}"
    );
    assert_eq!(
        marker::marker_end(&bytes),
        bytes.len(),
        "scanner must accept the entire marker"
    );
}

/// Returns owned lines for a renumbering case.
fn owned(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }

#[rstest::rstest]
#[case::simple(&["1. a", "3. b"], &["1. a", "2. b"])]
#[case::nested(
    &["1. a", "    1. sub", "    3. sub2", "2. b"],
    &["1. a", "    1. sub", "    2. sub2", "2. b"]
)]
fn renumbers_in_sequence(#[case] input: &[&str], #[case] expected: &[&str]) {
    assert_eq!(renumber_lists(&owned(input)), owned(expected));
}

#[test]
fn list_state_end_lists_at_zero_clears_indent_stack_and_counters() {
    let mut state = ListState::default();
    let _ = state.next_number(0, " ", "item");
    let _ = state.next_number(0, " ", "item");
    let _ = state.next_number(4, " ", "item");
    assert!(
        !state.levels.is_empty(),
        "expected content, got {:?}",
        state.levels
    );

    state.apply_block(
        Block {
            column: 0,
            kind: Kind::Heading,
        },
        false,
    );

    assert!(state.levels.is_empty(), "unexpected: {:?}", state.levels);
}

#[test]
fn list_state_next_number_increments_and_prunes_deeper_indents() {
    let mut state = ListState::default();
    assert_eq!(state.next_number(0, " ", "item"), 1);
    assert_eq!(state.next_number(0, " ", "item"), 2);
    // A deeper indent starts its own counter at 1.
    assert_eq!(state.next_number(4, " ", "item"), 1);
    assert_eq!(state.next_number(4, " ", "item"), 2);
    // Returning to the original indent prunes the deeper one and continues
    // counting from where the outer level left off.
    assert_eq!(state.next_number(0, " ", "item"), 3);
    assert!(!recognition::has_list_at(&state.levels, 4));
}

mod proptest_tests {
    //! Property tests for ordered list state invariants.
    //!
    //! These generated cases exercise the same `ListState` state machine
    //! used by `renumber_lists` across varied indent sequences.

    use proptest::prelude::*;

    use super::{Block, Kind, ListState, parse_numbered, recognition, renumber_lists};

    /// One step of a generated list history: an item at a marker column with
    /// its content offset, or a block at a column.
    #[derive(Clone, Debug)]
    enum Step {
        Item(usize, usize),
        Block(usize),
    }

    /// Generates an item or a block step over small columns.
    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            (0usize..=8, 2usize..=5).prop_map(|(indent, offset)| Step::Item(indent, offset)),
            (0usize..=10).prop_map(Step::Block),
        ]
    }

    /// Generates one document line from the shapes that start, continue or end a list.
    fn document_line() -> impl Strategy<Value = String> {
        let items = (0usize..=5, 1usize..=999)
            .prop_map(|(depth, n)| format!("{}{n}. item", " ".repeat(depth)));
        let others = prop::sample::select(vec![
            "",
            "text",
            "  para",
            "> quote",
            "- bullet",
            "-",
            "-\u{a0}nbsp",
            "```",
            "# heading",
            "---",
            "<div>",
            "<span>x",
            "   - child",
        ])
        .prop_map(str::to_string);
        prop_oneof![items, others]
    }

    proptest! {
        /// Renumbering rewrites only a numbered line's number and settles in one pass.
        ///
        /// Whatever ends a list or continues a paragraph, a line that is not a
        /// numbered item comes out byte for byte as it went in, a numbered
        /// item keeps everything but its number, and a second pass changes
        /// nothing.
        #[test]
        fn renumbering_changes_only_numbers_and_settles_in_one_pass(
            lines in proptest::collection::vec(document_line(), 0..=16),
        ) {
            let once = renumber_lists(&lines);
            prop_assert_eq!(once.len(), lines.len());
            for (before, after) in lines.iter().zip(&once) {
                match (parse_numbered(before), parse_numbered(after)) {
                    (Some((indent, _, sep, rest)), Some((out_indent, _, out_sep, out_rest))) => {
                        prop_assert_eq!((indent, sep, rest), (out_indent, out_sep, out_rest));
                    }
                    (None, None) => prop_assert_eq!(before, after),
                    _ => prop_assert!(false, "{before:?} became {after:?}"),
                }
            }
            prop_assert_eq!(renumber_lists(&once), once);
        }

        /// A block after a blank line ends a list exactly when it is left of the item's content column.
        ///
        /// Over generated marker indents, item counts and block shapes, a
        /// block left of the content column ends the list, so the next item
        /// restarts at one; the same block indented to the content column
        /// or beyond belongs to the last item, so the list keeps counting.
        #[test]
        fn a_separated_block_ends_the_list_only_left_of_the_content_column(
            marker_indent in 0usize..=3,
            items in 1usize..=5,
            block in prop::sample::select(vec![
                "text", "> quote", "- bullet", "<div>", "# heading", "---",
            ]),
            offset in 0usize..=4,
        ) {
            let pad = |width: usize| " ".repeat(width);
            let mut lines: Vec<String> = (0..items)
                .map(|n| format!("{}{}. item", pad(marker_indent), 5 + 3 * n))
                .collect();
            let block_indent = marker_indent + offset;
            // `N. ` puts an item's content three columns right of its marker.
            let is_inside_item = offset >= 3;
            lines.push(String::new());
            lines.push(format!("{}{block}", pad(block_indent)));
            lines.push(String::new());
            lines.push(format!("{}9. last", pad(marker_indent)));
            let out = renumber_lists(&lines);
            let expected_last = if is_inside_item { items + 1 } else { 1 };
            let expected = format!("{}{expected_last}. last", pad(marker_indent));
            prop_assert_eq!(out.last(), Some(&expected));
        }

        #[test]
        fn list_state_next_number_always_starts_at_1_for_new_indent(
            indents in proptest::collection::vec(0usize..=8, 1..=20),
        ) {
            let mut state = ListState::default();
            for &indent in &indents {
                // Capture absence before the call: `next_number` may
                // prune deeper counters, but the counter for `indent`
                // itself is only removed by an earlier shallower call.
                let was_absent = !recognition::has_list_at(&state.levels, indent);
                let returned = state.next_number(indent, " ", "item");
                if was_absent {
                    prop_assert_eq!(
                        returned,
                        1,
                        "indent {} first appeared (or re-emerged after pruning) but returned {}",
                        indent,
                        returned,
                    );
                }
            }
        }

        #[test]
        fn list_state_prunes_deeper_counters_when_returning_to_outer_indent(
            outer_count in 1usize..=6,
            deeper_count in 1usize..=6,
        ) {
            let mut state = ListState::default();
            for expected in 1..=outer_count {
                prop_assert_eq!(state.next_number(0, " ", "item"), expected);
            }
            for expected in 1..=deeper_count {
                prop_assert_eq!(state.next_number(4, " ", "item"), expected);
            }

            prop_assert_eq!(state.next_number(0, " ", "item"), outer_count + 1);
            prop_assert!(!recognition::has_list_at(&state.levels, 4));
            prop_assert_eq!(state.levels.first().map(|level| level.next), Some(outer_count + 2));
        }

        /// `end_lists_at` ends exactly the innermost lists whose items
        /// cannot contain the block: what remains is a prefix of the old
        /// stack whose every item contains the column, and every kept level's
        /// counter is unchanged.
        #[test]
        fn end_lists_at_keeps_the_prefix_that_contains_the_block(
            steps in proptest::collection::vec(step(), 1..=24),
        ) {
            let mut state = ListState::default();
            for step in steps {
                match step {
                    Step::Item(indent, offset) => {
                        let _ = state.next_number(indent, " ", "item");
                        state.record_content_column(indent + offset);
                    }
                    Step::Block(column) => {
                        let before = state.levels.clone();
                        state.apply_block(Block { column, kind: Kind::Paragraph }, true);
                        let expected = before.iter().take_while(|level| level.content <= column)
                            .copied().collect::<Vec<_>>();
                        prop_assert_eq!(&state.levels, &expected);
                        prop_assert!(state.levels.windows(2).all(|w| w[0].depth < w[1].depth));
                    }
                }
            }
        }
    }
}

#[path = "lists_zero_padding_tests.rs"]
mod zero_padding_tests;
