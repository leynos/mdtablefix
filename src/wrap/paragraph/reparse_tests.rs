//! Reconstruct logical paragraph segments from the public wrapper's output.

use proptest::prelude::*;
use rstest::rstest;

use crate::{
    process::WRAP_COLS,
    wrap::{Token, line_break_parts, tokenize_markdown, wrap_text},
};

/// A soft wrap rejoins with one space. A hard break terminates its segment,
/// including when it occurs on the last line of the paragraph.
fn logical_segments(lines: &[String]) -> Vec<(String, bool)> {
    let mut segments = Vec::new();
    let mut segment = String::new();
    for line in lines {
        let (body, hard) = line_break_parts(line);
        if !segment.is_empty() {
            segment.push(' ');
        }
        segment.push_str(&body);
        if hard {
            segments.push((std::mem::take(&mut segment), true));
        }
    }
    if !segment.is_empty() {
        segments.push((segment, false));
    }
    segments
}

#[rstest]
fn bare_reference_reparses_after_inline_code() {
    let suffix = " **bold**`code`";
    let head = format!("{}{suffix}", "a".repeat(WRAP_COLS - 1 - suffix.len()));
    let canonical = format!("{head} [1]");
    let wrapped = wrap_text(&[head, "[1]".to_owned()], WRAP_COLS);
    assert!(
        wrapped.len() > 1,
        "the reference must cross a wrap boundary"
    );
    let segments = logical_segments(&wrapped);
    assert_eq!(segments.len(), 1, "expected one soft-wrapped segment");
    let (body, hard) = segments.first().expect("checked one segment");
    assert!(!hard, "the bracket seam must remain soft");
    assert_eq!(
        tokenize_markdown(body),
        tokenize_markdown(&canonical),
        "rejoining a reference must not insert space after its opener"
    );
}

#[rstest]
fn overlong_inline_before_a_hard_break_stays_whole() {
    let literal = "`two words longer than the width`";
    let input = [format!("{literal}  "), "next".to_owned()];
    let output = wrap_text(&input, 12);
    assert_eq!(
        logical_segments(&output),
        vec![(literal.to_owned(), true), ("next".to_owned(), false)],
        "the hard break must delimit the unchanged code span"
    );
    let first = output.first().expect("expected the code line");
    assert!(
        matches!(tokenize_markdown(first).first(), Some(Token::Code { raw, .. }) if *raw == literal),
        "the entire literal must be a code token on the first physical line"
    );
}

proptest! {
    #[test]
    fn canonical_prose_and_breaks_survive_reparse(
        words in proptest::collection::vec("[a-z]{2,9}", 2..30),
        width in 12usize..50,
    ) {
        let prose = words.join(" ");
        let input = [format!("{prose}  "), "next paragraph segment".to_owned()];
        let once = wrap_text(&input, width);
        let expected = vec![(prose, true), ("next paragraph segment".to_owned(), false)];
        prop_assert_eq!(logical_segments(&once), expected, "wrap changed a segment or boundary");
        prop_assert_eq!(wrap_text(&once, width), once, "reparse changed the physical layout");
    }
}
