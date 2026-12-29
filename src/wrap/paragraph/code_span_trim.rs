//! Inline code-span edge-space trimming for pending prefixed paragraphs.
//!
//! This module trims only the leading and trailing spaces inside complete code
//! spans, preserving the exact fence length so literal shorter backtick runs
//! remain untouched as span content.

use std::{borrow::Cow, collections::HashSet};

use tracing::trace;

use crate::wrap::tokenize::{
    backticks::runs,
    inline_kernel::{literal_close, trim_edge},
};

/// Trim only synthetic spaces at the edges of complete inline code spans.
///
/// `synthetic_spaces` contains offsets introduced while joining prefixed lines;
/// authored spaces remain intact. A span is edited only when its closing run
/// has exactly the opener's length, so shorter literal runs stay content.
pub(super) fn trim_code_span_edge_spaces<'a>(
    text: &'a str,
    synthetic_spaces: &[usize],
) -> Cow<'a, str> {
    if !has_potential_synthetic_edge_space(text, synthetic_spaces) {
        return Cow::Borrowed(text);
    }

    let mut output = String::with_capacity(text.len());
    let mut consumed = 0;
    let synthetic: HashSet<usize> = synthetic_spaces.iter().copied().collect();
    let mut delimiters = runs(text, 0);
    while let Some(open) = delimiters.next() {
        let Some(start) = open.opener() else {
            continue;
        };
        let fence_len = open.end - start;
        let Some(close) =
            delimiters.find(|run| literal_close(run.width(), fence_len, run.is_escaped))
        else {
            break;
        };
        let Some((content_start, content_end)) =
            trimmed_bounds(text.as_bytes(), (open.end, close.start), &synthetic)
        else {
            continue;
        };
        let (Some(prefix), Some(content)) = (
            text.get(consumed..open.end),
            text.get(content_start..content_end),
        ) else {
            return Cow::Borrowed(text);
        };
        trace!(
            fence_len,
            content_start, content_end, "trimmed synthetic code-span edge spaces"
        );
        output.push_str(prefix);
        output.push_str(content);
        consumed = close.start;
    }
    if consumed == 0 {
        return Cow::Borrowed(text);
    }
    output.push_str(&text[consumed..]);
    Cow::Owned(output)
}

/// Return revised content bounds only when a synthetic edge can be dropped.
fn trimmed_bounds(
    bytes: &[u8],
    bounds: (usize, usize),
    synthetic: &HashSet<usize>,
) -> Option<(usize, usize)> {
    let (start, end) = bounds;
    let last = end.checked_sub(1)?;
    let drop_first = trim_edge(bytes, bounds, start, synthetic.contains(&start));
    let drop_last = trim_edge(bytes, bounds, last, synthetic.contains(&last));
    (drop_first || drop_last).then_some((
        start + usize::from(drop_first),
        end - usize::from(drop_last),
    ))
}

/// Limit the trim scan to joined lines that might have a synthetic code edge.
fn has_potential_synthetic_edge_space(text: &str, synthetic_spaces: &[usize]) -> bool {
    !synthetic_spaces.is_empty() && (text.contains("` ") || text.contains(" `"))
}

#[cfg(test)]
#[path = "code_span_trim_props.rs"]
mod props;

#[cfg(test)]
mod tests {
    //! Unit tests for code-span edge-space trimming.

    use std::borrow::Cow;

    use super::trim_code_span_edge_spaces;

    #[test]
    fn trims_synthetic_single_backtick_span_edge_spaces() {
        assert_eq!(
            trim_code_span_edge_spaces("` foo `", &[1, 5]),
            Cow::Borrowed("`foo`"),
        );
    }

    #[test]
    fn preserves_authored_edge_spaces_without_synthetic_metadata() {
        assert_eq!(
            trim_code_span_edge_spaces("calls ` foo ` now", &[]),
            Cow::Borrowed("calls ` foo ` now"),
        );
    }

    #[test]
    fn respects_multi_backtick_fences() {
        assert_eq!(
            trim_code_span_edge_spaces("`` foo ` bar ` baz ``", &[2, 18]),
            Cow::Borrowed("``foo ` bar ` baz``"),
        );
    }

    #[test]
    fn trims_synthetic_spaces_after_multibyte_prefix() {
        assert_eq!(
            trim_code_span_edge_spaces("é ` foo ` 末", &[4, 8]),
            Cow::Borrowed("é `foo` 末"),
        );
    }

    #[test]
    fn borrows_original_text_when_synthetic_offset_splits_unicode_scalar() {
        let text = "` é`";
        let trimmed = trim_code_span_edge_spaces(text, &[3]);

        assert!(matches!(
            trimmed,
            Cow::Borrowed(original) if std::ptr::eq(original, text)
        ));
    }

    /// An offset outside every span is neither a leading nor a trailing synthetic
    /// space, so it trims nothing. The function still takes its owned path because
    /// `has_potential_synthetic_edge_space` is satisfied textually, so the borrow
    /// state is deliberately not asserted: the contract under test is unchanged
    /// text and no panic on a non-matching offset.
    #[test]
    fn keeps_text_when_synthetic_offset_matches_no_span_edge() {
        let text = "` foo `";

        assert_eq!(trim_code_span_edge_spaces(text, &[0]), "` foo `");
    }
}
