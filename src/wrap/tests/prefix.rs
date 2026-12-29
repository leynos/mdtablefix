//! Prefix-focused wrap tests extracted to keep `tests.rs` below 400 lines.

use std::borrow::Cow;

use rstest::rstest;

use crate::wrap::{BlockquotePrefix, paragraph::PrefixContinuation, prefix_line, wrap_text};

#[rstest]
#[case("- item", "- ", "item", PrefixContinuation::Indent)]
#[case("  1. item", "  1. ", "item", PrefixContinuation::Indent)]
#[case("> quote", "> ", "quote", PrefixContinuation::RepeatWhole)]
#[case(
    "> - item",
    "> - ",
    "item",
    PrefixContinuation::RepeatOuter(Cow::Borrowed("> "))
)]
#[case("[^7]: note", "[^7]: ", "note", PrefixContinuation::Indent)]
#[case(
    "> [^7]: note",
    "> [^7]: ",
    "note",
    PrefixContinuation::RepeatOuter(Cow::Borrowed("> "))
)]
fn prefix_line_extracts_supported_prefixes(
    #[case] input: &str,
    #[case] expected_prefix: &str,
    #[case] expected_rest: &str,
    #[case] expected_continuation: PrefixContinuation<'static>,
) {
    let blockquote = BlockquotePrefix::parse(input);
    let inner = blockquote.map_or(input, |prefix| prefix.inner());
    let prefix = prefix_line(inner, blockquote).expect("supported prefix should parse");
    assert_eq!(
        prefix.prefix.as_ref(),
        expected_prefix,
        "prefix parser changed the first-line marker for {input:?}",
    );
    assert_eq!(
        prefix.rest, expected_rest,
        "prefix parser changed the content after the marker for {input:?}",
    );
    assert_eq!(
        prefix.continuation, expected_continuation,
        "prefix parser selected the wrong continuation policy for {input:?}",
    );
}

#[rstest]
#[case("")]
#[case("plain text")]
#[case("    code")]
#[case("| table |")]
#[case("# Heading")]
fn prefix_line_rejects_non_prefixed_lines(#[case] input: &str) {
    assert!(prefix_line(input, None).is_none());
}

#[test]
fn wrap_with_prefix_single_line() {
    let input = vec![">> hello world".to_owned()];
    let wrapped = wrap_text(&input, 80);
    assert_eq!(wrapped, vec![">> hello world".to_owned()]);
}

#[test]
fn wrap_with_prefix_multiline_uses_continuation() {
    let input = vec!["> alpha beta gamma".to_owned()];
    let wrapped = wrap_text(&input, 10);
    assert_eq!(
        wrapped,
        vec![
            "> alpha".to_owned(),
            "> beta".to_owned(),
            "> gamma".to_owned(),
        ]
    );
}

#[test]
fn wrap_text_repeats_nested_blockquote_prefix() {
    let prefix = "> > ";
    let input = vec![
        concat!(
            "> > This nested quote contains enough text to require wrapping so that we can verify ",
            "multi-level handling."
        )
        .to_owned(),
    ];
    let wrapped = wrap_text(&input, 80);
    assert!(wrapped.len() > 1);
    assert!(wrapped.iter().all(|line| line.starts_with("> > ")));
    let wrapped_payload = wrapped
        .iter()
        .map(|line| {
            line.strip_prefix(prefix)
                .expect("nested blockquote line keeps its prefix")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let normalized_payload = wrapped_payload
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        normalized_payload,
        input[0]
            .strip_prefix(prefix)
            .expect("original test input uses the nested blockquote prefix")
    );
}

#[rstest]
#[case::list(
    "- starts `an open span\n  closes here`",
    Some("- starts `an open span closes here`")
)]
#[case::footnote("[^7]: starts `an open span\n      closes here`", None)]
// Match only the outer quote on input, then emit the list indent on overflow.
#[case::matching_quoted_list(
    concat!(
        "> - starts `an open span\n",
        "> closes here` with plenty of trailing prose to force ",
        "the continuation prefix to appear on another line and again"
    ),
    Some(concat!(
        "> - starts `an open span closes here` with plenty of trailing prose to force\n",
        ">   the continuation prefix to appear on another line and again"
    ))
)]
#[case::nested_list_in_quote("> - starts `an open span\n>   closes here`", None)]
#[case::nested_footnote_in_quote("> [^7]: starts `an open span\n>       closes here`", None)]
#[case::blockquote(
    "> starts `an open span\n> closes here`",
    Some("> starts `an open span closes here`")
)]
fn deferred_code_span_keeps_each_continuation_policy(
    #[case] input: &str,
    #[case] folded: Option<&str>,
) {
    // Wide indentation and nested quote markers retain the original line boundary.
    let expected = folded.unwrap_or(input);
    let input = input.lines().map(str::to_owned).collect::<Vec<_>>();
    let expected = expected.lines().map(str::to_owned).collect::<Vec<_>>();

    let wrapped = wrap_text(&input, 80);

    assert_eq!(
        wrapped, expected,
        "deferred inline code changed its prefix policy for {input:?}",
    );
    assert_eq!(
        wrap_text(&wrapped, 80),
        wrapped,
        "deferred inline code did not reach a fixed point for {input:?}",
    );
}

#[test]
fn wrap_with_prefix_plain_indent_both_lines() {
    let input = vec!["  alpha beta gamma".to_owned()];
    let wrapped = wrap_text(&input, 10);
    assert_eq!(
        wrapped,
        vec![
            "  alpha".to_owned(),
            "  beta".to_owned(),
            "  gamma".to_owned(),
        ]
    );
}

#[rstest(
    input,
    width,
    expected,
    case(
        vec![
            concat!(
                "[^5]: Given When Then - Martin Fowler, accessed on 14 July 2025, ",
                "<https://martinfowler.com/bliki/GivenWhenThen.html>"
            )
            .to_owned(),
        ],
        80,
        vec![
            "[^5]: Given When Then - Martin Fowler, accessed on 14 July 2025,"
                .to_owned(),
            "      <https://martinfowler.com/bliki/GivenWhenThen.html>"
                .to_owned(),
        ]
    ),
    case(
        vec![
            concat!(
                "- [ ] Create a `HttpTravelTimeProvider` struct that implements the ",
                "`TravelTimeProvider` trait."
            )
            .to_owned(),
        ],
        70,
        vec![
            "- [ ] Create a `HttpTravelTimeProvider` struct that implements the"
                .to_owned(),
            "      `TravelTimeProvider` trait.".to_owned(),
        ]
    )
)]
fn wrap_text_preserves_prefixed_continuation_alignment(
    input: Vec<String>,
    width: usize,
    expected: Vec<String>,
) {
    let wrapped = wrap_text(&input, width);
    assert_eq!(wrapped, expected);
}
