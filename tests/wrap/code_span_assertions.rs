//! Checks for code-span edge spaces and rendered line widths in wrapping tests.

use unicode_width::UnicodeWidthStr;

#[track_caller]
pub(super) fn assert_no_md038_code_span(rendered: &str) {
    let mut remaining = rendered;
    while let Some((_, opening_tail)) = remaining.split_once('`') {
        let after_open = opening_tail.trim_start_matches('`');
        let fence_len = opening_tail.len() - after_open.len() + 1;
        let Some((code, tail)) = split_at_matching_run(after_open, fence_len) else {
            break;
        };
        let trimmed_code = code.trim_matches(' ');
        let leading_spaces = code.len() - code.trim_start_matches(' ').len();
        let trailing_spaces = code.len() - code.trim_end_matches(' ').len();
        let allows_edge_spaces = leading_spaces == 1
            && trailing_spaces == 1
            && trimmed_code.starts_with('`')
            && trimmed_code.ends_with('`');
        assert!(
            code.is_empty()
                || allows_edge_spaces
                || (!code.starts_with(' ') && !code.ends_with(' ')),
            "code span has leading or trailing space: {code:?} in {rendered:?}"
        );
        remaining = tail;
    }
}

/// Split only at a complete run of the opening width. Shorter and longer
/// runs are payload, so scanning resumes after the whole unmatched run.
fn split_at_matching_run(text: &str, fence_len: usize) -> Option<(&str, &str)> {
    let mut remaining = text;
    while let Some((before, after)) = remaining.split_once('`') {
        let tail = after.trim_start_matches('`');
        let run_len = after.len() - tail.len() + 1;
        if run_len == fence_len {
            let end = text.len() - remaining.len() + before.len();
            return Some((text.get(..end)?, tail));
        }
        remaining = tail;
    }
    None
}

#[track_caller]
pub(super) fn assert_no_line_exceeds_width(output: &[String], width: usize) {
    for line in output {
        let line_width = UnicodeWidthStr::width(line.as_str());
        assert!(
            line_width <= width,
            "line exceeds {width} columns with width {line_width}: {line:?}"
        );
    }
}

#[rstest::rstest]
#[case("字`x`a```b``tail", 2, Some(("字`x`a```b", "tail")))]
#[case("``界", 2, Some(("", "界")))]
#[case("x```y", 2, None)]
fn closing_run_must_match_the_whole_fence(
    #[case] text: &str,
    #[case] width: usize,
    #[case] expected: Option<(&str, &str)>,
) {
    assert_eq!(
        split_at_matching_run(text, width),
        expected,
        "incorrect span boundary for {text:?} and opening width {width}"
    );
}
