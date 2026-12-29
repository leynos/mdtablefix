//! Unit tests for footnote conversion.

use rstest::rstest;

use super::{
    convert_footnote_definitions,
    convert_footnotes,
    convert_inline_footnotes,
    map_footnote_lines,
    renumber_footnote_labels,
};

#[test]
fn converts_inline_numbers() {
    let input = vec!["See the docs.2".to_owned()];
    let expected = vec!["See the docs.[^1]".to_owned()];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn converts_final_list() {
    let input = vec![
        "Text.".to_owned(),
        String::new(),
        "## Footnotes".to_owned(),
        String::new(),
        " 1. First".to_owned(),
        " 2. Second".to_owned(),
    ];
    let expected = vec![
        "Text.".to_owned(),
        String::new(),
        "## Footnotes".to_owned(),
        String::new(),
        " [^1]: First".to_owned(),
        " [^2]: Second".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn converts_list_with_blank_lines() {
    let input = vec![
        "Text.".to_owned(),
        String::new(),
        "## Footnotes".to_owned(),
        String::new(),
        " 1. First".to_owned(),
        String::new(),
        " 2. Second".to_owned(),
        String::new(),
        "10. Tenth".to_owned(),
    ];
    let expected = vec![
        "Text.".to_owned(),
        String::new(),
        "## Footnotes".to_owned(),
        String::new(),
        " [^1]: First".to_owned(),
        String::new(),
        " [^2]: Second".to_owned(),
        String::new(),
        "[^3]: Tenth".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn idempotent_on_existing_block() {
    let input = vec![" [^1]: First".to_owned()];
    assert_eq!(convert_footnotes(&input), input);
}

#[test]
fn skips_with_existing_block() {
    let input = vec![
        "[^1]: Old".to_owned(),
        "## Footnotes".to_owned(),
        " 2. New".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), input);
}

#[test]
fn skips_without_h2() {
    let input = vec!["Text.".to_owned(), " 1. First".to_owned()];
    assert_eq!(convert_footnotes(&input), input);
}

#[test]
fn skips_when_list_not_last() {
    let input = vec![
        "## Footnotes".to_owned(),
        " 1. First".to_owned(),
        String::new(),
        "Tail.".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), input);
}

#[test]
fn skips_when_block_has_only_blanks() {
    let input = vec!["## Footnotes".to_owned(), String::new()];
    assert_eq!(convert_footnotes(&input), input);
}

#[test]
fn multiple_inline_notes_in_one_line() {
    let input = vec!["First.1 Then?2".to_owned()];
    let expected = vec!["First.[^1] Then?[^2]".to_owned()];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn ignores_non_numeric_footnote_block() {
    let input = vec!["Text.".to_owned(), " a. note".to_owned()];
    assert_eq!(convert_footnotes(&input), input);
}

#[test]
fn empty_input_returns_empty_vec() {
    let input: Vec<String> = Vec::new();
    let actual = convert_footnotes(&input);
    assert!(actual.is_empty(), "unexpected: {actual:?}");
}

#[test]
fn converts_only_final_contiguous_block() {
    let input = vec![
        "Intro.".to_owned(),
        "1. not a footnote".to_owned(),
        "More text.".to_owned(),
        "## Footnotes".to_owned(),
        "2. final".to_owned(),
    ];
    let expected = vec![
        "Intro.".to_owned(),
        "1. not a footnote".to_owned(),
        "More text.".to_owned(),
        "## Footnotes".to_owned(),
        "[^1]: final".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn renumbers_references_and_definitions() {
    let input = vec![
        "First reference.[^7]".to_owned(),
        "Second reference.[^3]".to_owned(),
        String::new(),
        "  [^3]: Third footnote".to_owned(),
        "  [^7]: Seventh footnote".to_owned(),
    ];
    let expected = vec![
        "First reference.[^1]".to_owned(),
        "Second reference.[^2]".to_owned(),
        String::new(),
        "  [^1]: Seventh footnote".to_owned(),
        "  [^2]: Third footnote".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn preserves_multiline_definition_blocks() {
    let input = vec![
        "Intro.[^2]".to_owned(),
        String::new(),
        "[^1]: Legacy footnote".to_owned(),
        "    More legacy context.".to_owned(),
        String::new(),
        "[^2]: Current footnote".to_owned(),
        "    Additional context.".to_owned(),
    ];
    let expected = vec![
        "Intro.[^1]".to_owned(),
        String::new(),
        "[^1]: Current footnote".to_owned(),
        "    Additional context.".to_owned(),
        String::new(),
        "[^2]: Legacy footnote".to_owned(),
        "    More legacy context.".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn assigns_new_numbers_to_unreferenced_definitions() {
    let input = vec![
        "Alpha.[^5]".to_owned(),
        "Beta.[^2]".to_owned(),
        String::new(),
        "[^1]: Legacy footnote".to_owned(),
        "[^2]: Beta footnote".to_owned(),
        "[^5]: Alpha footnote".to_owned(),
    ];
    let expected = vec![
        "Alpha.[^1]".to_owned(),
        "Beta.[^2]".to_owned(),
        String::new(),
        "[^1]: Alpha footnote".to_owned(),
        "[^2]: Beta footnote".to_owned(),
        "[^3]: Legacy footnote".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn updates_references_inside_definitions() {
    let input = vec![
        "Intro.[^4]".to_owned(),
        String::new(),
        "[^4]: See [^2] for context".to_owned(),
        "[^2]: Base note".to_owned(),
    ];
    let expected = vec![
        "Intro.[^1]".to_owned(),
        String::new(),
        "[^1]: See [^2] for context".to_owned(),
        "[^2]: Base note".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn renumbers_numeric_list_without_heading() {
    let input = vec![
        "First reference.[^7]".to_owned(),
        "Second reference.[^3]".to_owned(),
        String::new(),
        "1. Legacy footnote".to_owned(),
        "3. Third footnote".to_owned(),
        "7. Seventh footnote".to_owned(),
    ];
    let expected = vec![
        "First reference.[^1]".to_owned(),
        "Second reference.[^2]".to_owned(),
        String::new(),
        "[^1]: Seventh footnote".to_owned(),
        "[^2]: Third footnote".to_owned(),
        "[^3]: Legacy footnote".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), expected);
}

#[test]
fn leaves_numeric_list_without_references_unchanged() {
    let input = vec![
        "Ordinary list:".to_owned(),
        "1. Apples".to_owned(),
        "2. Bananas".to_owned(),
    ];
    assert_eq!(convert_footnotes(&input), input);
}

/// Asserts the inline stage rewrites bare numeric references and leaves the
/// label stage's work alone.
///
/// `process_stream_inner` calls the stages separately, each side of the passes
/// that measure text, so each has to stop at its own half; a whole-document
/// test cannot see one stage taking on the other's work. The inline stage
/// writes the number the reference was written with — `docs.2` becomes
/// `[^2]` — and leaves the sequencing to `renumber_footnote_labels`, which
/// numbers the distinct references by first encounter.
#[rstest]
#[case::bare_reference_keeps_its_written_number(vec!["See docs.2"], vec!["See docs.[^2]"])]
#[case::label_untouched(vec!["Intro.[^7]"], vec!["Intro.[^7]"])]
#[case::definition_untouched(vec![" [^1]: First"], vec![" [^1]: First"])]
#[case::ordered_item_untouched(vec![" 1. First"], vec![" 1. First"])]
fn inline_stage_rewrites_only_bare_references(
    #[case] input: Vec<&str>,
    #[case] expected: Vec<&str>,
) {
    assert_eq!(convert_inline_footnotes(&owned(&input)), owned(&expected));
}

/// Asserts the definition stage settles only the block structure.
///
/// It leaves a bare numeric reference to the inline stage that runs before it,
/// and it leaves the numbering to the label stage that runs before that: a
/// header already carrying the number it keeps is not numbered again, because
/// the free pool reaches exactly the definitions no reference points at, and
/// would move them to the end in line order.
#[rstest]
#[case::bare_reference_untouched(vec!["See docs.2"], vec!["See docs.2"])]
#[case::block_reordered_by_its_settled_numbers(
    vec![
        "First reference.[^7]",
        "Second reference.[^3]",
        "",
        "  [^7]: Seventh footnote",
        "  [^3]: Third footnote",
    ],
    vec![
        "First reference.[^7]",
        "Second reference.[^3]",
        "",
        "  [^3]: Third footnote",
        "  [^7]: Seventh footnote",
    ],
)]
fn definition_stage_leaves_bare_references_to_the_inline_stage(
    #[case] input: Vec<&str>,
    #[case] expected: Vec<&str>,
) {
    assert_eq!(
        convert_footnote_definitions(&owned(&input)),
        owned(&expected),
    );
}

/// Asserts the label stage's numbering survives the definitions stage.
///
/// The two stages run either side of the passes that measure text, so the
/// definitions stage sees labels that are already final. Numbering them again
/// from its own scan would reach the definitions no reference points at — the
/// pool never reaches the referenced ones — and move them to the end of the
/// block in line order, undoing the position the label stage gave them.
#[test]
fn definition_stage_keeps_the_numbers_the_label_stage_settled() {
    let input = owned(&[
        "First reference.[^7]",
        "Second reference.[^3]",
        "",
        "1. Legacy footnote",
        "3. Third footnote",
        "7. Seventh footnote",
    ]);
    let expected = owned(&[
        "First reference.[^1]",
        "Second reference.[^2]",
        "",
        "[^1]: Seventh footnote",
        "[^2]: Third footnote",
        "[^3]: Legacy footnote",
    ]);

    let labelled = renumber_footnote_labels(&convert_inline_footnotes(&input));

    assert_eq!(convert_footnote_definitions(&labelled), expected);
}

/// Owns a case's lines for the stages, which take `&[String]`.
fn owned(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }

/// Confirms the documented `map_footnote_lines` example holds: the pass edits
/// a copy and leaves the caller's lines untouched.
#[test]
fn map_footnote_lines_edits_a_copy() {
    let lines = vec!["a".to_owned(), "b".to_owned()];
    let mapped = map_footnote_lines(&lines, |copy| copy[0] = "c".to_owned());
    assert_eq!(
        mapped,
        ["c".to_owned(), "b".to_owned()],
        "expected the pass to change only the copy"
    );
    assert_eq!(
        lines,
        ["a".to_owned(), "b".to_owned()],
        "expected the caller's lines to stay untouched"
    );
}

#[rstest]
#[case::close(["```rust", "note.7", "```"])]
#[case::quote_exit(["> ~~~", "> note.7", "> note.8"])]
fn inline_conversion_resumes_after_fenced_text(#[case] literal: [&str; 3]) {
    let mut source = literal.map(String::from).to_vec();
    source.push("note.7".to_owned());
    let mut expected = literal.map(String::from).to_vec();
    expected.push("note.[^7]".to_owned());
    assert_eq!(
        convert_inline_footnotes(&source),
        expected,
        "only prose after the fence should be converted"
    );
}
