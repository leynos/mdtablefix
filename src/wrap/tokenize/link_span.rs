//! Locate balanced inline-link and image spans without allocating token text.
//!
//! The helper composes the tokenizer's existing label and destination parsers
//! so internal transforms can share Markdown boundary rules without exposing a
//! new public token variant or duplicating parenthesis handling.

use std::ops::Range;

use super::{
    parsing::{parse_link_text, parse_link_url},
    scanning::{bracket_follows_escaped_bang, has_odd_backslash_escape_bytes},
};

/// Reports whether an unescaped link or image opener begins at `start`.
///
/// An offset past the end cannot open anything, an escaped delimiter is literal
/// text, and a bracket immediately after an escaped bang belongs to the image
/// syntax the author escaped rather than a link of its own.
fn starts_link_or_image(bytes: &[u8], start: usize) -> bool {
    if start >= bytes.len() || has_odd_backslash_escape_bytes(bytes, start) {
        return false;
    }
    bytes.get(start) != Some(&b'[') || !bracket_follows_escaped_bang(bytes, start)
}

/// Return the complete source span for an inline link or image.
///
/// Escaped openers and reference labels without an inline destination are not
/// classified. The returned range borrows the caller's original source.
pub(crate) fn link_or_image_span(text: &str, start: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    if !starts_link_or_image(bytes, start) {
        return None;
    }

    let label_start = if text.get(start..)?.starts_with('!') {
        start + '!'.len_utf8()
    } else {
        start
    };
    let text_end = parse_link_text(text, label_start)?;
    let url_end = parse_link_url(text, text_end)?;
    Some(start..url_end)
}

#[cfg(test)]
mod tests {
    //! Unit tests for Markdown link-span parsing.

    use super::*;

    #[rstest::rstest]
    #[case::link("[label](destination)", 0, Some(0..20))]
    #[case::image("![alt](image(a).png)", 0, Some(0..20))]
    #[case::reference("[label]", 0, None)]
    #[case::inside_scalar("é[a](b)", 1, None)]
    #[case::after_scalar("é[a](b)", 2, Some(2..8))]
    #[case::past_end("[a](b)", usize::MAX, None)]
    #[case::escaped_link(r"\[label](destination)", 1, None)]
    #[case::escaped_image(r"\![alt](destination)", 2, None)]
    #[case::escaped_open_paren(r"[label](destination\(part)", 0, Some(0..26))]
    #[case::escaped_close_paren(r"[label](destination\)part)", 0, Some(0..26))]
    #[case::escaped_label_bracket(r"[a\]](destination...)", 0, Some(0..21))]
    fn locates_complete_span(
        #[case] input: &str,
        #[case] start: usize,
        #[case] expected: Option<Range<usize>>,
    ) {
        assert_eq!(
            link_or_image_span(input, start),
            expected,
            "wrong link span at byte {start} of {input:?}"
        );
    }
}
