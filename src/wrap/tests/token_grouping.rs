//! Tests for inline tokenisation and span grouping.
//!
//! These cases exercise `segment_inline` tokenisation and
//! `determine_token_span` span grouping from `crate::wrap`, covering
//! trailing-punctuation grouping after code and link tokens, multi-token
//! coupling for footnote references and adjacent links, splitting before
//! embedded inline links, and the parenthesized inline citation coupling added
//! in issue #325. An unspaced token before an inline code span is coupled to it
//! whatever its spelling, so the table pins emphasis, hyphenated, parenthesized,
//! accented and CJK runs alike. The suite includes positive grouping cases,
//! negative cases that prevent over-coupling at non-opener positions, and
//! escaped-sequence preservation.

use rstest::rstest;

use super::super::{inline::determine_token_span, tokenize::segment_inline};

#[rstest]
#[case("`code`!", "`code`!")]
#[case("[link](url).", "[link](url).")]
#[case("plain,", "plain,")]
#[case("`code`,", "`code`,")]
#[case("`VarGuard`s", "`VarGuard`s")]
#[case("`class`'s", "`class`'s")]
#[case("`code`-style", "`code`-style")]
#[case("`code`!`more`", "`code`!`more`")]
#[case("`code` `more`", "`code`")]
#[case("`code` `more`,", "`code`")]
#[case("[link](url),", "[link](url),")]
#[case("[link](url)[another](url2)", "[link](url)[another](url2)")]
#[case("[link](url) [another](url2)", "[link](url) [another](url2)")]
#[case("`code` ,", "`code` ,")]
#[case("`code` !", "`code` !")]
#[case("[link](url) .", "[link](url) .")]
#[case("`code!`", "`code!`")]
#[case("[link!](url)", "[link!](url)")]
#[case("(`code`)", "(`code`)")]
#[case("[`code`]", "[`code`]")]
#[case("（`code`）", "（`code`）")]
#[case("「`code`」", "「`code`」")]
#[case("([link](url))", "([link](url))")]
#[case("word([link](url))", "word([link](url))")]
#[case("word([1](url))([2](url2))", "word([1](url))([2](url2))")]
#[case("[[link](url)]", "[[link](url)]")]
#[case("**bold**`code`", "**bold**`code`")]
#[case("pre-`LLMPort`", "pre-`LLMPort`")]
#[case("(API-`Foo`)", "(API-`Foo`)")]
#[case("pré-`code`", "pré-`code`")]
#[case("字-`code`", "字-`code`")]
#[case("plain`code`", "plain`code`")]
// A dash run is a break only as a whole line; inside a paragraph it is an
// ordinary unspaced token, so it binds like any other under the class rule.
#[case("---`code`", "---`code`")]
fn determine_token_span_groups_related_tokens(#[case] input: &str, #[case] expected_group: &str) {
    let tokens = segment_inline(input);
    let (end, width) = determine_token_span(&tokens, 0);
    let grouped = tokens
        .get(..end)
        .expect("token span must be in bounds")
        .join("");
    assert_eq!(grouped, expected_group);
    assert_eq!(width, unicode_width::UnicodeWidthStr::width(expected_group));
}

#[rstest]
#[case("word([link](url))", 1, "([link](url))")]
#[case("word([1](url))([2](url2))", 1, "([1](url))([2](url2))")]
#[case("word([1](url))([2](url2))", 4, "([2](url2))")]
fn determine_token_span_groups_citation_openers(
    #[case] input: &str,
    #[case] start: usize,
    #[case] expected_group: &str,
) {
    let tokens = segment_inline(input);
    let (end, width) = determine_token_span(&tokens, start);
    let grouped = tokens
        .get(start..end)
        .expect("token span must be in bounds")
        .join("");
    assert_eq!(grouped, expected_group);
    assert_eq!(width, unicode_width::UnicodeWidthStr::width(expected_group));
}

#[rstest]
#[case("word [link](url)", 0, "word")]
#[case("word([link](url))", 2, "[link](url))")]
#[case("word([link](url))", 3, ")")]
fn determine_token_span_does_not_overcouple_citation_tokens(
    #[case] input: &str,
    #[case] start: usize,
    #[case] expected_group: &str,
) {
    let tokens = segment_inline(input);
    let (end, width) = determine_token_span(&tokens, start);
    let grouped = tokens
        .get(start..end)
        .expect("token span must be in bounds")
        .join("");
    assert_eq!(grouped, expected_group);
    assert_eq!(width, unicode_width::UnicodeWidthStr::width(expected_group));
}

#[test]
fn determine_token_span_keeps_space_before_code_as_a_break() {
    let tokens = segment_inline("word `code`");
    let (end, width) = determine_token_span(&tokens, 1);

    assert_eq!(
        tokens.get(1..end).expect("token span must be in bounds"),
        [" "]
    );
    assert_eq!(width, 1);
}

#[rstest]
#[case("word[link](url)", &["word", "[link](url)"])]
#[case("word[link][reference]", &["word", "[link][reference]"])]
#[case(
    "word[link](url)[another](url2)",
    &["word", "[link](url)", "[another](url2)"]
)]
#[case("word([link](url))", &["word", "(", "[link](url)", ")"])]
#[case("([link](url))", &["(", "[link](url)", ")"])]
#[case("word![img](url)", &["word", "![img](url)"])]
fn segment_inline_splits_before_embedded_links(#[case] input: &str, #[case] expected: &[&str]) {
    let tokens = segment_inline(input);
    let actual: Vec<&str> = tokens.iter().map(String::as_str).collect();
    assert_eq!(actual, expected);
}

#[rstest]
#[case(r"\[link](url)")]
#[case(r"word\[link](url)")]
#[case(r"\![img](url)")]
#[case(r"word\![img](url)")]
#[case(r"\([link](url))")]
#[case(r"word\([link](url))")]
fn segment_inline_preserves_escaped_link_literals(#[case] input: &str) {
    assert_eq!(segment_inline(input), vec![input.to_owned()]);
}
