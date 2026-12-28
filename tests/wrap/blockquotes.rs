//! Blockquote wrapping tests.

use rstest::rstest;

use super::{wrap_assertions::assert_wrapped_blockquote, *};

#[test]
fn test_wrap_blockquote() {
    let input = lines_vec![
        "> **Deprecated**: A :class:`WebSocketRouter` and its `add_route` API should be used to \
         instantiate resources.",
    ];
    let output = process_stream(&input);
    assert_eq!(
        output,
        lines_vec![
            "> **Deprecated**: A :class:`WebSocketRouter` and its `add_route` API should be",
            "> used to instantiate resources.",
        ]
    );
}

#[test]
fn test_wrap_blockquote_nested() {
    let input = lines_vec![concat!(
        "> > This nested quote contains enough text to require wrapping so that we ",
        "can verify multi-level handling."
    )];
    let output = process_stream(&input);
    assert_wrapped_blockquote(&output, "> > ", 2);
    let joined = output
        .iter()
        .map(|l| l.trim_start_matches("> > "))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(joined, input[0].trim_start_matches("> > "));
}

#[test]
fn test_wrap_blockquote_mixed_indentation() {
    let input = lines_vec![
        "> \t> \tThis blockquote uses both spaces and tabs in the prefix to test mixed \
         indentation handling.",
    ];
    let output = process_stream(&input);
    assert_wrapped_blockquote(&output, "> \t> \t", 2);
    let joined = output
        .iter()
        .map(|l| l.trim_start_matches("> \t> \t"))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(joined, input[0].trim_start_matches("> \t> \t"));
}

#[rstest]
#[case::bare(">")]
#[case::matching_prose_prefix("> ")]
#[case::additional_spaces(">   ")]
fn test_wrap_blockquote_with_blank_lines(#[case] separator: &str) {
    let input = lines_vec![
        concat!(
            "> The first paragraph in this quote is deliberately long enough to wrap ",
            "across multiple lines so"
        ),
        "> demonstrate the behaviour.",
        separator,
        concat!(
            "> The second paragraph is also extended to trigger wrapping in order to ",
            "ensure blank lines"
        ),
        "> are preserved correctly.",
    ];
    let output = process_stream(&input);
    assert_eq!(
        output,
        [
            "> The first paragraph in this quote is deliberately long enough to wrap across",
            "> multiple lines so demonstrate the behaviour.",
            separator,
            "> The second paragraph is also extended to trigger wrapping in order to ensure",
            "> blank lines are preserved correctly.",
        ],
        "each paragraph must refill independently around the authored separator"
    );
    assert!(
        output.iter().all(|line| line.len() <= 80),
        "quoted lines must fit the width: {output:?}"
    );
    assert_eq!(process_stream(&output), output, "refill must be stable");
}

#[test]
fn test_wrap_blockquote_extra_whitespace() {
    let input = lines_vec![
        ">    Extra spacing should not prevent correct wrapping of this quoted text that exceeds \
         the line width.",
    ];
    let output = process_stream(&input);
    assert_wrapped_blockquote(&output, ">    ", 2);
    let joined = output
        .iter()
        .map(|l| l.trim_start_matches(">    "))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(joined, input[0].trim_start_matches(">    "));
}

#[test]
fn test_wrap_blockquote_short() {
    let input = lines_vec!["> short"];
    let output = process_stream(&input);
    assert_eq!(output, input);
}

#[rstest]
#[case::spaced("> > ")]
#[case::compact(">>")]
fn nested_blockquote_fences_are_preserved(#[case] prefix: &str) {
    let input = lines_vec![
        format!("{prefix}```rust"),
        format!("{prefix}fn main() {{}}"),
        format!("{prefix}```"),
    ];

    assert_eq!(process_stream(&input), input);
}

#[test]
fn decreasing_depth_ends_a_nested_blockquote_fence() {
    let input = lines_vec![
        "> > ```rust",
        "> > let quoted = true;",
        concat!(
            "> This depth-one prose follows the implicitly closed nested fence and is long ",
            "enough to wrap."
        ),
    ];

    let output = process_stream(&input);

    assert_eq!(
        output,
        lines_vec![
            "> > ```rust",
            "> > let quoted = true;",
            "> This depth-one prose follows the implicitly closed nested fence and is long",
            "> enough to wrap.",
        ]
    );
    let emitted_prose = output[2..]
        .iter()
        .map(|line| line.strip_prefix("> ").expect("prose should remain quoted"))
        .collect::<Vec<_>>()
        .join(" ");
    let source_prose = input[2]
        .strip_prefix("> ")
        .expect("source prose should be quoted");
    assert_eq!(emitted_prose, source_prose);
}

#[test]
fn wraps_a_list_item_inside_a_blockquote() {
    let input = lines_vec![concat!(
        "> - This list item contains enough prose to wrap onto multiple lines while retaining ",
        "its compound prefix."
    )];

    let output = process_stream(&input);

    assert_eq!(
        output,
        lines_vec![
            "> - This list item contains enough prose to wrap onto multiple lines while",
            ">   retaining its compound prefix.",
        ]
    );
}

#[test]
fn wraps_an_ordered_list_inside_a_nested_blockquote() {
    let input = lines_vec![concat!(
        "> > 1. This ordered item contains enough prose to wrap while preserving both quote ",
        "levels on every continuation."
    )];

    let output = process_stream(&input);

    assert_eq!(
        output,
        lines_vec![
            "> > 1. This ordered item contains enough prose to wrap while preserving both",
            "> >    quote levels on every continuation.",
        ]
    );
}

#[rstest]
#[case::quote("> ", "> ")]
#[case::list("- ", "  ")]
fn refill_overlong_paragraph(#[case] first: &str, #[case] tail: &str) {
    let start = "one two three four five six seven eight nine ten eleven twelve thirteen";
    let input = [
        format!("{first}{start} fourteen fifteen sixteen"),
        format!("{tail}short"),
        format!("{tail}tail words here."),
    ];
    let output = process_stream(&input);
    assert_eq!(
        output,
        [
            format!("{first}{start}"),
            format!("{tail}fourteen fifteen sixteen short tail words here."),
        ],
        "continuations should refill the last wrapped line",
    );
    assert_eq!(process_stream(&output), output, "refill must be stable");
}

#[rstest]
#[case::short("> one\n> two\n> three", "> one two three")]
#[case::blank("> one\n>\n> two", "> one\n>\n> two")]
#[case::spaces("> one\n> two  \n> three", "> one two  \n> three")]
#[case::slash("> one\n> two\\\n> three", "> one two\\\n> three")]
#[case::depth("> one\n> > two\n> > three\n> four", "> one\n> > two three\n> four")]
#[case::list("> one\n> - two\n> three", "> one\n> - two\n> three")]
#[case::heading("> one\n> # two\n> three", "> one\n> # two\n> three")]
#[case::fence(
    "> one\n> ~~~\n> two\n> ~~~\n> three",
    "> one\n> ~~~\n> two\n> ~~~\n> three"
)]
fn refill_only_quoted_prose(#[case] source: &str, #[case] expected: &str) {
    let input = source.lines().map(str::to_owned).collect::<Vec<_>>();
    let output = process_stream(&input);
    assert_eq!(output.join("\n"), expected, "quote boundaries changed");
    assert_eq!(
        process_stream(&output),
        output,
        "quote refill must be stable"
    );
}

#[test]
fn refill_quoted_prose_around_an_overlong_link() {
    let link = format!("> [migration guide](docs/{}.md)", "a".repeat(90));
    let input = lines_vec!["> see", "> the", link, "> for", "> details"];
    assert_eq!(
        process_stream(&input),
        lines_vec!["> see the", link, "> for details"],
        "the link must remain atomic while the surrounding text refills",
    );
}

#[test]
fn plain_continuations_still_refill_as_one_paragraph() {
    let source = lines_vec![
        concat!(
            "one two three four five six seven eight nine ten eleven twelve thirteen ",
            "fourteen fifteen sixteen",
        ),
        "short",
        "tail words here.",
    ];
    assert_eq!(
        process_stream(&source),
        process_stream(&[source.join(" ")]),
        "plain soft breaks must not affect the fit",
    );
}
