//! Shared maximal backtick runs and exact-length closure for inline Markdown.

use std::collections::{HashMap, VecDeque};

use super::inline_kernel::{scan_run, tick_end};

/// Byte boundaries of one non-empty, maximal run of ASCII backticks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::wrap) struct Run {
    /// First tick, always a UTF-8 scalar boundary.
    pub(in crate::wrap) start: usize,
    /// Exclusive end of the run.
    pub(in crate::wrap) end: usize,
    /// Whether an odd number of backslashes precedes the first tick.
    pub(in crate::wrap) is_escaped: bool,
}

impl Run {
    /// An escape consumes the first tick only, so the remaining ticks may
    /// open a new span. A closer, in contrast, must be the whole run.
    pub(in crate::wrap) fn opener(self) -> Option<usize> {
        let start = self.start + usize::from(self.is_escaped);
        (start < self.end).then_some(start)
    }

    /// The delimiter length in bytes equals the number of ASCII ticks.
    pub(in crate::wrap) fn width(self) -> usize { self.end - self.start }
}

/// Iterate over whole runs at or after a checked byte offset.
///
/// If the search begins inside a run, no suffix is a valid closing fence.
/// Rewind over a split escape prefix once to seed parity at arbitrary offsets.
pub(in crate::wrap) fn runs(text: &str, from: usize) -> impl Iterator<Item = Run> + '_ {
    let bytes = text.as_bytes();
    let mut cursor = if text.is_char_boundary(from) {
        from
    } else {
        text.len()
    };
    if cursor > 0 && bytes.get(cursor - 1..=cursor) == Some(b"``".as_slice()) {
        cursor = tick_end(bytes, cursor);
    }
    while cursor > 0 && bytes[cursor - 1] == b'\\' {
        cursor -= 1;
    }
    std::iter::from_fn(move || {
        let (start, end, is_escaped) = scan_run(bytes, cursor)?;
        cursor = end;
        Some(Run {
            start,
            end,
            is_escaped,
        })
    })
}

/// The last escaped candidate wins if no literal close exists or the first
/// literal could open a later span. A later escaped run counts for lookahead.
pub(super) fn select_close(mut matching: impl Iterator<Item = Run>) -> Option<usize> {
    let mut escaped = None;
    while let Some(run) = matching.next() {
        if run.is_escaped {
            escaped = Some(run.end);
        } else {
            return escaped
                .filter(|_| matching.next().is_some())
                .or(Some(run.end));
        }
    }
    escaped
}

/// Index the suffix only on the first unescaped opener. Keep even an empty
/// index so later unmatched lengths never trigger a second traversal.
#[derive(Default)]
pub(in crate::wrap) struct BacktickSearch {
    /// Remaining candidates in source order, or no scan yet.
    by_width: Option<HashMap<usize, VecDeque<Run>>>,
    /// Number of source bytes covered by index construction.
    #[cfg(test)]
    indexed_bytes: usize,
}

impl BacktickSearch {
    /// Find a close for an opener ending at `after`. The next call must lie
    /// beyond the chosen close, or beyond the opener if no close exists.
    pub(in crate::wrap) fn close(
        &mut self,
        text: &str,
        after: usize,
        length: usize,
    ) -> Option<usize> {
        let index = self.by_width.get_or_insert_with(|| {
            #[cfg(test)]
            {
                self.indexed_bytes += text.len() - after;
            }
            let mut index = HashMap::<usize, VecDeque<Run>>::new();
            for run in runs(text, after) {
                index.entry(run.width()).or_default().push_back(run);
            }
            index
        });
        let queue = index.get_mut(&length)?;
        while queue.front().is_some_and(|run| run.end <= after) {
            queue.pop_front();
        }
        select_close(queue.iter().copied())
    }
}

/// Visit each eligible opener outside a previously selected span, reporting
/// the opening range and the optional exclusive end of its matching close.
/// A caller may stop at the first unmatched opener or continue past it.
pub(in crate::wrap) fn candidates<'a>(
    text: &'a str,
    mut close: impl FnMut(usize, usize) -> Option<usize> + 'a,
) -> impl Iterator<Item = (std::ops::Range<usize>, Option<usize>)> + 'a {
    let mut after = 0;
    runs(text, 0).filter_map(move |run| {
        if run.start < after {
            return None;
        }
        let start = run.opener()?;
        let end = close(run.end, run.end - start);
        after = end.unwrap_or(run.end);
        Some((start..run.end, end))
    })
}

#[cfg(test)]
#[path = "backticks_tests.rs"]
mod tests;
