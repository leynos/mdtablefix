//! Reserve HTML table source for the converter during HTML protection.

use super::{TABLE_END_RE, TABLE_START_RE, TABLE_TAG_RE};

/// Nesting depth follows the converter's per-line tag counts.
#[derive(Default)]
pub(crate) struct TableExtent(usize);

impl TableExtent {
    /// Include the outer closing line so its tags cannot open another block.
    pub(crate) fn contains(&mut self, line: &str) -> bool {
        if self.0 == 0 && !TABLE_START_RE.is_match(line.trim_start()) {
            return false;
        }
        let (opens, closes) = tag_counts(line);
        self.0 = (self.0 + opens).saturating_sub(closes);
        true
    }
}

/// Count nested tags exactly as the HTML conversion buffer does.
pub(super) fn tag_counts(line: &str) -> (usize, usize) {
    (
        TABLE_TAG_RE.find_iter(line).count(),
        TABLE_END_RE.find_iter(line).count(),
    )
}
