//! Tests for YAML frontmatter handling in process functions.

use mdtablefix::process::{Options, process_stream, process_stream_inner};
use rstest::rstest;

#[rstest]
#[case(
    vec!["---", "title: Example", "author: Test", "---", "# Heading", "|A|B|", "|1|2|"],
    true,
    Some(vec!["---", "title: Example", "author: Test", "---"]),
)]
#[case(
    vec!["---", "title: Example", "...", "Body text"],
    true,
    Some(vec!["---", "title: Example", "...", "Body text"]),
)]
#[case(
    vec!["# Heading", "|A|B|", "|1|2|"],
    false,
    None,
)]
#[case(
    vec!["---", "Not frontmatter", "More text"],
    false,
    None,
)]
fn frontmatter_detection_behaviour(
    #[case] raw: Vec<&str>,
    #[case] has_frontmatter: bool,
    #[case] expected_prefix: Option<Vec<&str>>,
) {
    let first_line = *raw.first().expect("non-empty frontmatter fixture");
    let input: Vec<String> = raw.into_iter().map(str::to_owned).collect();
    let out = process_stream(&input);
    assert!(!out.is_empty(), "expected content, got {out:?}");

    if has_frontmatter {
        if let Some(prefix) = expected_prefix {
            for (i, expected_line) in prefix.iter().enumerate() {
                assert_eq!(
                    out.get(i).map(String::as_str),
                    Some(*expected_line),
                    "incorrect frontmatter row {i}"
                );
            }
        }
    } else if first_line == "---" {
        // Unmatched opener case: --- is treated as body content
        let joined = out.join("\n");
        assert!(
            out.first().is_some_and(|line| line.contains("---")),
            "unmatched opener missing"
        );
        assert!(joined.contains("Not frontmatter"));
        assert!(joined.contains("More text"));
    } else {
        // No frontmatter case: body processed normally
        assert_eq!(
            out.first().map(String::as_str),
            Some("# Heading"),
            "missing body heading"
        );
        assert!(out.len() >= 2);
    }
}

#[test]
fn process_stream_inner_does_not_handle_frontmatter() {
    // process_stream_inner should NOT handle frontmatter - it's the caller's
    // responsibility. This test verifies that behavior.
    let input = vec![
        "---".to_owned(),
        "title: Example".to_owned(),
        "---".to_owned(),
        "# Heading".to_owned(),
    ];
    let out = process_stream_inner(
        &input,
        Options {
            headings: false,
            ..Default::default()
        },
    );
    // process_stream_inner doesn't split frontmatter, so --- is treated as body
    // With headings: false, lines should pass through unchanged
    assert_eq!(out, input, "the inner pass must retain all four lines");
}
