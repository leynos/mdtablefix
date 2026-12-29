//! Tests for markdownlint directive handling during wrapping.
//!
//! These tests ensure that comment directives such as
//! `<!-- markdownlint-disable-next-line -->` remain on their own line
//! after processing. HTML block comments interrupt prose regardless of their
//! contents. Comments following text on the same line remain part of the prose.

#[macro_use]
#[path = "common/mod.rs"]
mod common;
use mdtablefix::process_stream;
use rstest::rstest;

/// The disable-next-line directive must remain intact after wrapping.
#[test]
fn test_markdownlint_disable_next_line_preserved() {
    let input = lines_vec![
        "[roadmap](./roadmap.md) and expands on the design ideas described in",
        "<!--  markdownlint-disable-next-line  MD013  -->",
    ];
    let output = process_stream(&input);
    assert_eq!(output, input);
}

/// The disable-next-line directive must remain intact when in the middle of the input.
#[test]
fn test_markdownlint_disable_next_line_preserved_middle() {
    let input = lines_vec![
        "This is the first line.",
        "<!--  markdownlint-disable-next-line  MD013  -->",
        "This is the third line.",
    ];
    let output = process_stream(&input);
    assert_eq!(output, input);
}

/// A block comment interrupts a paragraph even when it exceeds the wrap width.
#[test]
fn long_block_comment_stays_on_its_own_line() {
    let input = lines_vec![
        "Intro text that preludes a lengthy comment.",
        concat!(
            "<!-- This comment contains many words and should remain intact ",
            "even when it exceeds the configured wrap width. -->"
        ),
    ];
    assert_eq!(
        process_stream(&input),
        input,
        "wrapping must preserve a long HTML block comment verbatim"
    );
}

/// Other markdownlint directives should also remain on their own lines, even
/// when indented or combined with multiple rule names.
#[rstest]
#[case("<!-- markdownlint-disable-line MD001 MD005 -->")]
#[case("<!-- markdownlint-enable MD001 -->")]
#[case("    <!-- markdownlint-disable -->")]
#[case("<!--  markdownlint-disable   MD001   MD002  -->")]
#[case("<!-- MarkDownLint-disable-line MD003 -->")]
#[case("<!-- MARKDOWNLINT-disable-next-line MD004 MD005 -->")]
fn test_markdownlint_directive_variants_preserved(#[case] directive: &str) {
    let input = lines_vec!["A preceding line.", directive];
    let output = process_stream(&input);
    assert_eq!(output, input);
}

/// HTML block boundaries depend on the opener, independently of directive syntax.
#[rstest]
#[case::unrelated("<!-- markdowndisable -->")]
#[case::extra_text("<!-- markdownlint-disable --> extra")]
#[case::typo("<!-- markdownlnt-disable-line MD001 -->")]
fn preserves_comment_block_and_resumes_wrapping(#[case] comment: &str) {
    let input = lines_vec!["Text before.", comment, "Text", "after."];
    assert_eq!(
        process_stream(&input),
        lines_vec!["Text before.", comment, "Text after."],
        "the entire closing line belongs to the HTML block"
    );
}

#[rstest]
#[case::missing_close("<!-- markdownlint-disable")]
#[case::incomplete_tag("<!-- markdownlint-disable-line MD001 ")]
fn unclosed_comment_preserves_remaining_lines(#[case] opener: &str) {
    let input = lines_vec![
        "Text before.",
        opener,
        "Still",
        "inside.",
        "",
        "More",
        "text."
    ];
    assert_eq!(
        process_stream(&input),
        input,
        "an unclosed HTML comment protects all remaining lines, including blanks"
    );
}

#[rstest]
#[case::ordinary("<!-- a note -->")]
#[case::misspelt("<!-- markdownlnt-disable-line MD001 -->")]
#[case::directive_text("<!-- markdownlint-disable -->")]
fn inline_comment_stays_in_prose(#[case] comment: &str) {
    let input = lines_vec!["Intro", format!("words {comment}"), "and more."];
    assert_eq!(
        process_stream(&input),
        [format!("Intro words {comment} and more.")],
        "a comment after prose must not interrupt its paragraph"
    );
}
