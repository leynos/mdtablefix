//! Unit tests for inline Markdown tokenization.

use std::cell::Cell;

use proptest::prelude::*;
use rstest::rstest;

use super::*;

#[test]
fn segment_inline_handles_multibyte_tokens() {
    let tokens = segment_inline("ßß `λ` фин");
    assert_eq!(
        tokens,
        vec![
            String::from("ßß"),
            String::from(" "),
            String::from("`λ`"),
            String::from(" "),
            String::from("фин"),
        ]
    );
}

#[test]
fn link_with_trailing_punctuation() {
    let tokens = segment_inline("see [link](url).");
    assert_eq!(tokens, vec!["see", " ", "[link](url)", "."]);
}

#[test]
fn image_with_nested_parentheses() {
    let tokens = segment_inline("![alt](path(a(b)c))");
    assert_eq!(tokens, vec!["![alt](path(a(b)c))"]);
}

#[test]
fn inline_code_fences() {
    let tokens = segment_inline("use ``cmd`` now");
    assert_eq!(tokens, vec!["use", " ", "``cmd``", " ", "now"]);
}

#[test]
fn segment_inline_handles_backslash_terminated_code_span() {
    let tokens = segment_inline(r"Install to `C:\path\bin\` and add");
    assert_eq!(
        tokens,
        vec![
            "Install",
            " ",
            "to",
            " ",
            r"`C:\path\bin\`",
            " ",
            "and",
            " ",
            "add"
        ]
    );
}

#[test]
fn unmatched_backticks() {
    let tokens = segment_inline("bad `code span");
    assert_eq!(tokens, vec!["bad", " ", "`", "code", " ", "span"]);
}

#[test]
fn tokenize_marks_trailing_newline() {
    let tokens = tokenize_markdown("foo\n");
    assert_eq!(tokens, vec![Token::Text("foo"), Token::Newline]);
}

#[test]
fn tokenize_handles_crlf() {
    let tokens = tokenize_markdown("foo\r\nbar");
    assert_eq!(
        tokens,
        vec![Token::Text("foo"), Token::Newline, Token::Text("bar")]
    );
}

#[test]
fn segment_inline_splits_escaped_triple_backticks() {
    let tokens = segment_inline(r"\`\`\`ignore");
    assert_eq!(tokens, vec![r"\`", r"\`", r"\`", "ignore"]);
}

#[test]
fn tokenize_markdown_treats_escaped_triple_backticks_as_text() {
    let tokens = tokenize_markdown(r"\`\`\`ignore");
    assert_eq!(tokens, vec![Token::Text(r"\`\`\`ignore")]);
}

#[test]
fn segment_inline_splits_escaped_inline_backtick() {
    let tokens = segment_inline(r"foo\`bar");
    assert_eq!(tokens, vec![r"foo\`", "bar"]);
}

#[test]
fn tokenize_markdown_treats_escaped_inline_backtick_as_text() {
    let tokens = tokenize_markdown(r"foo\`bar");
    assert_eq!(tokens, vec![Token::Text(r"foo\`bar")]);
}

#[test]
fn tokenize_markdown_preserves_nested_blockquote_fences() {
    let source = "> > ```rust\n> > let value = **literal**;\n> > ```";

    assert_eq!(
        tokenize_markdown(source),
        vec![
            Token::Fence("> > ```rust"),
            Token::Newline,
            Token::Fence("> > let value = **literal**;"),
            Token::Newline,
            Token::Fence("> > ```"),
        ]
    );
}

#[rstest]
#[case::german_umlauts(r"ß\`å", vec![r"ß\`", "å"])]
#[case::chinese_characters(r"前\`后", vec![r"前\`", "后"])]
fn segment_inline_splits_escaped_backtick_adjacent_to_multibyte(
    #[case] input: &str,
    #[case] expected: Vec<&str>,
) {
    let tokens = segment_inline(input);
    assert_eq!(tokens, expected);
}

#[rstest]
#[case::german_umlauts(r"ß\`å")]
#[case::chinese_characters(r"前\`后")]
fn tokenize_markdown_treats_escaped_backtick_adjacent_to_multibyte_as_text(#[case] input: &str) {
    let tokens = tokenize_markdown(input);
    assert_eq!(tokens, vec![Token::Text(input)]);
}

#[rstest]
#[case("[λ](url)")]
#[case("![λ](url)")]
fn plain_text_tracks_escape_parity_across_long_runs(#[case] opener: &str) {
    for pairs in [0, 1, 16_384] {
        let prefix = format!("é{}", "\\".repeat(2 * pairs));
        let escaped = format!("{prefix}\\{opener}界");
        let text = format!("{escaped}{opener}");
        assert_eq!(
            segment_inline(&text),
            [escaped.as_str(), opener],
            "only the second opener should split after {pairs} pairs"
        );
        assert_eq!(
            segment_inline(&format!("{prefix}{opener}")),
            [prefix.as_str(), opener],
            "an even escape run should leave the opener active after {pairs} pairs"
        );
    }
}

thread_local! {
    /// Count forward parity updates and every byte inspected in a backwards
    /// escape check on this test thread, including unsuccessful probes.
    pub(super) static PARITY_WORK: Cell<usize> = const { Cell::new(0) };
}

#[rstest]
#[case("![λ](url)")]
#[case("([λ](url))")]
fn escaped_opener_has_linear_parity_work(#[case] opener: &str) {
    for length in [33, 257, 2049, 32769] {
        let text = format!("é{}{opener}", "\\".repeat(length));
        PARITY_WORK.set(0);
        let tokens = segment_inline(&text);
        let work = PARITY_WORK.get();
        assert_eq!(tokens, [text.as_str()], "escaped opener split at {length}");
        // One forward pass and at most one lookbehind at the bracket.
        assert!(
            (2 * length..=2 * text.len()).contains(&work),
            "expected linear parity work for {length} backslashes before {opener}, saw {work}"
        );
    }
}

proptest! {
    #[test]
    fn plain_text_boundaries_follow_escape_pairs(
        pairs in 0_usize..128,
        prefix in "[é界🦀]{1,8}",
        label in "[λ字🦀]{1,8}",
    ) {
        // Build expected tokens from the grammar before concatenation. The
        // multibyte prefix must clear the initial unmatched backslash.
        let plain = format!("\\{prefix}{}", "\\\\".repeat(pairs));
        let link = format!("[{label}](url)");
        let image = format!("!{link}");
        for construct in [
            vec![link.as_str()],
            vec![image.as_str()],
            vec!["(", link.as_str(), ")"],
        ] {
            let markup = construct.concat();
            let even = format!("{plain}{markup}界");
            let mut expected = vec![plain.as_str()];
            expected.extend(construct);
            expected.push("界");
            prop_assert_eq!(segment_inline(&even), expected, "active markup in {:?}", even);

            let literal = format!("{plain}\\{markup}界");
            let odd = format!("{literal}{link}");
            prop_assert_eq!(
                segment_inline(&odd),
                [literal.as_str(), link.as_str()],
                "escaped markup followed by active link in {:?}", odd
            );
        }
    }
}
