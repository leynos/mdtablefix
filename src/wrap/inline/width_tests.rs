//! Compare incremental fitting with a deliberately slow whole-candidate oracle.

use proptest::prelude::*;
use rstest::rstest;
use unicode_width::UnicodeWidthStr;

use super::{
    InlineFragment,
    fit_fragments,
    flush_all_but_last,
    flush_boundary_link,
    join_touching_fragments,
    line_width,
    merge_whitespace_only_lines,
    rebalance_atomic_tails,
    render_line,
    should_flush_boundary_link,
    wrap_buffer,
};
use crate::wrap::width;

/// Recompute every first-fit decision from the full proposed line. The
/// postprocessors are shared so a mismatch isolates the fitting strategy.
fn recompute(buffer: &[InlineFragment], limit: usize) -> Vec<Vec<InlineFragment>> {
    let mut raw = Vec::new();
    let mut current = Vec::new();
    let mut text = String::new();
    for fragment in buffer {
        let proposed = format!("{text}{}", fragment.text);
        if !current.is_empty() && proposed.width() > limit {
            raw.push(std::mem::take(&mut current));
            text.clear();
        }
        text.push_str(&fragment.text);
        current.push(fragment.clone());
    }
    raw.push(current);
    let mut grouped = merge_whitespace_only_lines(&raw, limit);
    rebalance_atomic_tails(&mut grouped, limit);
    grouped
}

/// Refit after every insertion, including those the cache skips.
fn reference(fragments: &[InlineFragment], limit: usize) -> Vec<String> {
    let mut buffer = Vec::new();
    let mut lines = Vec::new();
    for fragment in fragments {
        if should_flush_boundary_link(&lines, &buffer, fragment, limit) {
            lines.push(render_line(&buffer, false, !lines.is_empty()));
            buffer.clear();
            if fragment.is_whitespace() {
                continue;
            }
        }
        buffer.push(fragment.clone());
        let mut grouped = recompute(&buffer, limit);
        if grouped.len() > 1 && !flush_boundary_link(&grouped, limit, &mut lines, &mut buffer) {
            flush_all_but_last(&mut grouped, &mut lines);
            buffer = grouped.pop().unwrap_or_default();
        }
    }
    if !buffer.is_empty() {
        lines.push(render_line(&buffer, true, !lines.is_empty()));
    }
    lines
}

#[rstest]
#[case(0, 0, true, 1)]
#[case(1, 0, false, 1)]
#[case(usize::MAX, usize::MAX, true, 1)]
#[case(usize::MAX, 0, false, 1)]
#[case(usize::MAX - 1, usize::MAX, true, 1)]
#[case(0, usize::MAX, false, usize::MAX)]
fn column_extremes(
    #[case] used: usize,
    #[case] limit: usize,
    #[case] near: bool,
    #[case] available: usize,
) {
    assert_eq!(
        width::near_full(used, limit),
        near,
        "wrong boundary-link decision"
    );
    assert_eq!(
        width::available(limit, used),
        available,
        "wrong prefix reservation"
    );
    assert_eq!(
        width::extend(usize::MAX, used),
        usize::MAX,
        "columns must not wrap"
    );
    assert_eq!(
        width::fits_carry(usize::MAX, used, limit),
        limit == usize::MAX && used == 0,
        "an overflowing carry must be rejected"
    );
}

proptest! {
    #[test]
    fn arithmetic_matches_checked_whole_sums(
        used in any::<usize>(),
        extra in any::<usize>(),
        limit in any::<usize>(),
    ) {
        let sum = used.checked_add(extra);
        let spaced = sum.and_then(|total| total.checked_add(1));
        prop_assert_eq!(
            width::fits_spaced(used, extra, limit),
            spaced.is_some_and(|total| total <= limit),
            "a carry must count its join space",
        );
        prop_assert_eq!(
            width::fits_carry(used, extra, limit),
            sum.is_some_and(|total| total <= limit),
            "a tight carry must not invent a space",
        );
        prop_assert_eq!(
            width::near_full(used, limit),
            matches!(limit.checked_sub(used), Some(0 | 1)),
            "a boundary link needs zero or one spare column",
        );
    }

    #[test]
    fn additive_runs_and_refitting_agree(
        parts in prop::collection::vec(
            prop::sample::select(vec![
                "a", " ", "  ", "界", "👩", "\u{200d}", "💻", "e", "\u{301}", "!",
                "[label](u)", "`a b`", "ل", "ا",
            ]),
            1..25,
        ),
        narrow in 0usize..24,
    ) {
        let source = parts.concat();
        let raw = parts.into_iter().map(|text| InlineFragment::new(text.to_owned())).collect();
        let fragments = join_touching_fragments(raw, &mut None);
        let measured = source.width();
        prop_assert_eq!(line_width(&fragments), measured, "the grouped seams must be additive");
        for limit in [narrow, measured.saturating_sub(1), measured, measured + 1] {
            let expected = reference(&fragments, limit);
            let actual = fit_fragments(fragments.clone(), limit, wrap_buffer);
            prop_assert_eq!(actual, expected, "incremental layout at width {}", limit);
        }
    }
}
