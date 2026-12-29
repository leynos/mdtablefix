//! Joins inline fragments that the source writes with no whitespace between.
//!
//! The wrapper may break a line only where the source already has
//! whitespace, because Markdown renders a soft line break as a space. This
//! module turns that rule into the fragment stream's shape: after grouping,
//! any two neighbouring non-whitespace fragments become one, leaving the
//! whitespace fragments as the only places `textwrap` can break.

use super::fragment::InlineFragment;
use crate::wrap::observer::ObserverHandle;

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
    let edges: Vec<_> = fragments
        .iter()
        .map(|fragment| {
            let text = fragment.text.as_str();
            let solid = |c: char| !c.is_whitespace();
            (
                text.chars().next().is_some_and(solid),
                text.chars().next_back().is_some_and(solid),
            )
        })
        .collect();
    let mut source = fragments.into_iter();
    let mut start = 0;
    let mut joined = Vec::new();
    while let Some(first) = source.next() {
        let end = super::seams::run_end(&edges, start);
        let remaining = end - start - 1;
        if remaining == 0 {
            joined.push(first);
        } else {
            let mut text = first.text;
            for fragment in source.by_ref().take(remaining) {
                text.push_str(&fragment.text);
            }
            joined.push(InlineFragment::new_observed(text, observer));
        }
        start = end;
    }
    joined
}

#[cfg(test)]
mod tests {
    //! Check that the Unicode adapter supplies real seam text to the kernel.

    use proptest::prelude::*;
    use rstest::rstest;

    use super::{InlineFragment, join_touching_fragments};

    #[rstest]
    #[case("`Mutex`/", "`MutexGuard`", 1)]
    #[case("word", " [1]", 2)]
    #[case("word\u{a0}", "界", 2)]
    fn edge_text_decides_the_cut(#[case] left: &str, #[case] right: &str, #[case] runs: usize) {
        let input = [left, right].map(|s| InlineFragment::new(s.to_owned()));
        let joined = join_touching_fragments(input.into(), &mut None);
        assert_eq!(
            joined.len(),
            runs,
            "wrong partition for {left:?} followed by {right:?}"
        );
    }

    proptest! {
        #[test]
        fn runs_preserve_grouped_text(parts in prop::collection::vec(".{1,12}", 0..32)) {
            let source = parts.concat();
            let fragments = parts.into_iter().map(InlineFragment::new).collect();
            let joined = join_touching_fragments(fragments, &mut None);
            let restored: String = joined.iter().map(|f| f.text.as_str()).collect();
            prop_assert_eq!(restored, source);
            for (a, b) in joined.iter().zip(joined.iter().skip(1)) {
                prop_assert!(a.text.ends_with(char::is_whitespace) || b.text.starts_with(char::is_whitespace));
            }
        }
    }
}
