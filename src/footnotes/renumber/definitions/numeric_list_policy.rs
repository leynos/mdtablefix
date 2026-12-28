//! Policy for promoting a trailing ordered list into footnote definitions.
//!
//! The policy couples candidate-range presence with suppression by an
//! existing definition block, so callers cannot retain an orphaned skip flag.

use std::ops::Range;

/// Whether rows in a trailing numeric list can become footnote definitions.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum NumericListConversion {
    /// No trailing numeric-list candidate range was found.
    Absent,
    /// Rows in this half-open source range may be promoted.
    Eligible(Range<usize>),
    /// An existing footnote block suppresses this candidate range.
    SuppressedByExistingBlock(Range<usize>),
}

impl NumericListConversion {
    /// Builds a policy from the candidate range and existing-block status.
    ///
    /// For example, `Some(2..5)` with an existing definition block becomes
    /// `SuppressedByExistingBlock(2..5)`. A missing range always becomes
    /// `Absent`, even if the existing-block flag is set.
    pub(super) fn from_candidate_range(
        candidate_range: Option<Range<usize>>,
        has_existing_definition_block: bool,
    ) -> Self {
        match candidate_range {
            None => Self::Absent,
            Some(range) if has_existing_definition_block => Self::SuppressedByExistingBlock(range),
            Some(range) => Self::Eligible(range),
        }
    }

    /// Returns whether `row` is eligible under this policy.
    ///
    /// For `Eligible(2..5)`, rows 2, 3, and 4 are allowed, while rows 1 and 5
    /// are rejected. Absent and suppressed policies reject every row.
    pub(super) fn allows_row(&self, row: usize) -> bool {
        match self {
            Self::Eligible(range) => range.contains(&row),
            Self::Absent | Self::SuppressedByExistingBlock(_) => false,
        }
    }
}
