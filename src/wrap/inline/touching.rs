//! Joins inline fragments that the source writes with no whitespace between.
//!
//! The wrapper may break a line only where the source already has
//! whitespace, because Markdown renders a soft line break as a space. This
//! module turns that rule into the fragment stream's shape: after grouping,
//! any two neighbouring non-whitespace fragments become one, leaving the
//! whitespace fragments as the only places `textwrap` can break.

use super::fragment::InlineFragment;
use crate::wrap::{link_reference::is_list_marker_word, observer::ObserverHandle};

/// Joins fragments that meet with no whitespace between them.
///
/// Markdown renders a soft line break as a space, so a break is only safe where
/// the source already has whitespace. Grouping couples most attached
/// constructs, but not every shape: `(` before a reference link, a code span
/// after `/`, `-[` before prose, or `**` before a code span each reached the
/// wrapper as two fragments with nothing between them. Merging every touching
/// pair here makes the whitespace fragments the only break opportunities, so
/// wrapping can never insert a space into the rendered text.
///
/// A merged run is a new fragment, so its classification is reported to
/// `observer` exactly as grouping reports the fragments it built.
pub(super) fn join_touching_fragments(
    fragments: Vec<InlineFragment>,
    observer: &mut ObserverHandle<'_>,
) -> Vec<InlineFragment> {
    let mut runs: Vec<Vec<InlineFragment>> = Vec::new();
    let mut fragments = fragments.into_iter().peekable();
    while let Some(fragment) = fragments.next() {
        // A newly exposed marker can change block role on the next pass.
        // Keep its separator and the marker itself in the preceding run.
        if let Some(previous) = runs.last_mut().filter(|_| fragment.is_whitespace())
            && let Some(marker) = fragments.next_if(|next| starts_block_word(&next.text))
        {
            previous.push(fragment);
            previous.push(marker);
            continue;
        }
        match runs.last_mut() {
            Some(run)
                if run
                    .last()
                    .is_some_and(|previous| touches(previous, &fragment)) =>
            {
                run.push(fragment);
            }
            _ => runs.push(vec![fragment]),
        }
    }
    runs.into_iter()
        .map(|run| merge_run(run, observer))
        .collect()
}

/// Returns one fragment for a run, concatenating and classifying it once.
///
/// A run of one keeps its fragment as grouping built it; a longer run is
/// joined into a single buffer so a long whitespace-free run costs linear time.
fn merge_run(run: Vec<InlineFragment>, observer: &mut ObserverHandle<'_>) -> InlineFragment {
    match <[InlineFragment; 1]>::try_from(run) {
        Ok([only]) => only,
        Err(run) => InlineFragment::new_observed(
            run.iter().map(|fragment| fragment.text.as_str()).collect(),
            observer,
        ),
    }
}

/// Returns whether `next` follows `previous` with no whitespace between them.
///
/// Grouping sometimes couples a leading space into a fragment (a bare bracket
/// reference carries the space before it), so the test reads the text at the
/// seam rather than the fragment kinds.
fn touches(previous: &InlineFragment, next: &InlineFragment) -> bool {
    let previous_ends_solid = previous
        .text
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace());
    let next_starts_solid = next.text.chars().next().is_some_and(|c| !c.is_whitespace());
    previous_ends_solid && next_starts_solid
}

/// Keep a word such as `#252` off the left margin of a new line.
///
/// Escaped hashes and links begin with other characters. A genuine heading
/// has already been handled by the block classifier before inline fitting.
fn starts_block_word(text: &str) -> bool {
    text.starts_with(['#', '>']) || is_list_marker_word(text)
}
