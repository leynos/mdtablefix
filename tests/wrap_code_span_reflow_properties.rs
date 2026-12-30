//! Property tests for cross-line inline-code wrapping stability.

use mdtablefix::wrap::{Token, tokenize_markdown, wrap_text};
use proptest::prelude::*;
use unicode_width::UnicodeWidthStr;

proptest! {
    #[test]
    fn prefixed_cross_line_code_span_with_tail_reaches_a_fixed_point(
        before in "[a-z]{4,16}( [a-z]{4,16}){1,3}",
        code_first in "[a-z]{8,24}",
        code_second in "[a-z]{8,24}",
        tail in "[a-z]{4,12}( [a-z]{4,12}){4,10}",
        width in 48usize..=80,
    ) {
        let input = vec![
            format!("- {before} `{code_first}"),
            format!("  {code_second}` {tail}"),
            "  concluding words extend the same list item.".to_string(),
        ];

        let joined_span = format!("`{code_first} {code_second}`");
        prop_assume!(UnicodeWidthStr::width(joined_span.as_str()) <= width - 2);

        let once = wrap_text(&input, width);
        prop_assert!(once.iter().any(|line| line.contains(&joined_span)));
        for word in tail.split_whitespace() {
            prop_assert!(
                once.iter()
                    .any(|line| line.split_whitespace().any(|actual| actual == word))
            );
        }
        prop_assert_eq!(wrap_text(&once, width), once);
    }

    #[test]
    fn conforming_cross_line_code_span_never_becomes_overlong(
        first in "[a-z]{20,36}",
        second in "[a-z]{20,36}",
        third in "[a-z]{20,36}",
        width in 48usize..=64,
    ) {
        let joined_span = format!("`{first} {second} {third}`");
        let input = vec![
            "Introductory prose:".to_string(),
            format!("`{first}"),
            second,
            format!("{third}`"),
        ];
        prop_assume!(input.iter().all(|line| UnicodeWidthStr::width(line.as_str()) <= width));
        prop_assume!(UnicodeWidthStr::width(joined_span.as_str()) > width);

        let output = wrap_text(&input, width);

        prop_assert_eq!(&output, &input);
        prop_assert!(output.iter().all(|line| UnicodeWidthStr::width(line.as_str()) <= width));
    }
}

#[test]
fn shared_runs_preserve_links_literal_ticks_and_inflections_across_lines() {
    // A word immediately after the closer selects VerbatimFlush for a
    // pending list prefix. Tokenization then sees two physical lines.
    let input = [
        "- See [guide](docs) and ``call".to_owned(),
        "  `literal` here``s today.".to_owned(),
    ];
    let output = wrap_text(&input, 100);
    assert_eq!(
        output, input,
        "the inflected list continuation must stay verbatim"
    );
    let rendered = output.join("\n");
    let tokens = tokenize_markdown(&rendered);
    assert_eq!(
        tokens
            .iter()
            .filter(|token| matches!(token, Token::Newline))
            .count(),
        1,
        "the tokenizer must retain the source boundary: {tokens:?}"
    );
    assert!(
        tokens.contains(&Token::Code {
            raw: "`literal`",
            fence: "`",
            code: "literal"
        }),
        "only the inner span closes on the same line: {tokens:?}"
    );
}

#[rstest::rstest]
#[case::ordinary_paragraph("See [guide](docs) and ", "", "s")]
#[case::prefixed_possessive("- See [guide](docs) and ", "  ", "'s")]
fn joined_continuations_keep_the_suffix_on_the_outer_code_token(
    #[case] prefix: &str,
    #[case] indent: &str,
    #[case] suffix: &str,
) {
    let input = [
        format!("{prefix}``call"),
        format!("{indent}`literal` here``{suffix} today."),
    ];
    let output = wrap_text(&input, 100);
    let raw = format!("``call `literal` here``{suffix}");
    let expected = format!("{prefix}{raw} today.");
    assert_eq!(
        output,
        [expected],
        "the link, literal delimiters and suffix must survive the join"
    );
    let rendered = output.join("\n");
    assert_eq!(
        tokenize_markdown(&rendered),
        [
            Token::Text(prefix),
            Token::Code {
                raw: &raw,
                fence: "``",
                code: "call `literal` here",
            },
            Token::Text(" today."),
        ],
        "the suffix belongs to the raw span and the inner ticks to its payload"
    );
}
