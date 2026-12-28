//! Fenced code block helpers.
//!
//! Fence state is keyed by marker character, marker length, and blockquote
//! depth. Keeping those values together prevents a closing marker from a
//! shallower quote or a different marker family from ending the wrong block.
//!
//! The transition relation itself lives in the [`kernel`] submodule, which is
//! pure and is the body Verus proves. This module owns only the regex parsing
//! that turns a source line into the kernel's line features, so every pass that
//! asks whether a line is literal code draws the same answer from the same
//! transition function.

mod kernel;

mod line;

// Only the fence tests build an expected state by hand; production callers take
// one from the transition that produced it.
#[cfg(test)]
pub(crate) use kernel::opener;
pub(crate) use kernel::{
    FenceState as KernelState,
    LineFeatures,
    agrees_with_opener,
    compression_changes_region,
    fence_step,
};
pub use kernel::{Region, classify_regions};
pub use line::is_fence;
use line::{FenceLine, features_at_depth};
use tracing::{debug, trace};

use super::paragraph::{ParagraphState, ParagraphWriter};

/// Handle a potential fence line, updating state and emitting the line when needed.
///
/// Returns `true` if the line was processed as a fence.
pub(crate) fn handle_fence_line(
    line: &str,
    inner_content: &str,
    depth: usize,
    writer: &mut ParagraphWriter<'_>,
    state: &mut ParagraphState,
    tracker: &mut FenceTracker,
) -> bool {
    if !tracker.observe_inner(inner_content, depth) {
        return false;
    }

    writer.push_verbatim(state, line);
    true
}

/// Working alias for the kernel's opening-fence state.
type FenceState = KernelState;

/// The fence transition observed while processing one source line.
///
/// Each variant describes the active fence at the source line's blockquote
/// depth before and after the tracker consumes that line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FenceObservation {
    /// The line is not a fence marker and leaves this depth outside a fence.
    ///
    /// This also covers an unmarked line at a shallower blockquote depth that
    /// implicitly ends a fence opened deeper in the document.
    Outside,
    /// The line opens a fence at this depth, leaving the depth inside it.
    ///
    /// An older fence at a deeper quote depth may have ended implicitly first.
    Opened,
    /// The line is ordinary content in a fence and leaves the depth inside it.
    InsideContent,
    /// The line looks like a fence marker but does not close the active fence.
    ///
    /// This includes incompatible marker families, shorter runs, and same-
    /// family markers carrying a non-blank info string.
    InteriorMarker,
    /// The line is a matching closing marker and leaves the depth outside.
    Closed,
}

/// A source-line fence observation paired with the kernel's view of that line.
///
/// Callers that need the kernel's [`LineFeatures`] obtain them here rather than
/// re-deriving them from a second parse. Keeping both alongside the transition
/// makes [`FenceTracker`] the single authority for the line's classification.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ObservedFence {
    /// The tracker transition for the complete source line.
    pub(crate) observation: FenceObservation,
    /// The kernel's view of the line, already stepped over by the transition.
    ///
    /// This is the same value the batch [`classify_regions`](kernel::classify_regions)
    /// path derives, computed here from the tracker's one regex match instead
    /// of a second one.
    pub(crate) features: Option<LineFeatures>,
}

/// Tracks Markdown fenced code block state across lines.
///
/// The tracker centralises fence matching logic so that callers share the
/// same semantics for opening and closing blocks.
///
/// # Examples
///
/// ```
/// use mdtablefix::wrap::FenceTracker;
///
/// let mut tracker = FenceTracker::new();
/// assert!(!tracker.in_fence(0));
/// assert!(tracker.observe("```rust", 0));
/// assert!(tracker.in_fence(0));
/// assert!(tracker.observe("```", 0));
/// assert!(!tracker.in_fence(0));
/// ```
#[derive(Default, Debug)]
pub struct FenceTracker {
    /// The active opener, or `None` between fenced blocks.
    state: Option<FenceState>,
}

impl FenceTracker {
    /// Create a new tracker with no active fence.
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Update the tracker with a potential fence line.
    ///
    /// Returns `true` when the line is treated as a fence marker and updates
    /// the internal state accordingly.
    ///
    /// # Panics
    ///
    /// Panics when the fence regular expression yields an empty marker, which
    /// would indicate the regex is inconsistent with Markdown fence rules.
    #[must_use]
    pub fn observe(&mut self, line: &str, depth: usize) -> bool {
        self.observe_inner(FenceLine::parse(line).inner, depth)
    }

    /// Observe a fence after its blockquote prefix has already been removed.
    ///
    /// The caller supplies `depth` separately because the inner text no longer
    /// carries enough information to recover the quote nesting.
    fn observe_inner(&mut self, line: &str, depth: usize) -> bool {
        self.observe_step(features_at_depth(depth, line), depth)
    }

    /// Update the tracker from already-parsed line features.
    ///
    /// The decision itself belongs to [`fence_step`]; this method only reports
    /// the transition and whether the line was treated as a fence marker. The
    /// events below are emitted from the before/after states rather than
    /// alongside each rule, so the tracing stays accurate however the kernel
    /// grows.
    fn observe_step(&mut self, features: Option<LineFeatures>, depth: usize) -> bool {
        let before = self.state;

        // Every line is stepped, fence-shaped or not: dropping below the
        // opening quote depth ends the fence implicitly, whatever the line is.
        let (next, _) = fence_step(
            self.state,
            features.unwrap_or_else(|| LineFeatures::prose(depth)),
        );
        self.state = next;

        if let Some(features) = features {
            Self::report_fence_marker(before, next, features);
            true
        } else {
            Self::report_implicit_close(before, next, depth);
            false
        }
    }

    /// Emit the `implicit_close` event when the line's depth dropped below the
    /// open fence's, which ends that fence before the line is read.
    ///
    /// The event reports the *line's* depth, not the resulting state, because a
    /// delimiter on the same line opens a fresh fence afterwards. Reporting the
    /// resulting state would hide the closure that made it possible.
    fn report_implicit_close(before: Option<FenceState>, after: Option<FenceState>, depth: usize) {
        if let Some(open) = before
            && after.is_none_or(|next| next.open_depth != open.open_depth)
        {
            debug!(
                transition = "implicit_close",
                reason = "blockquote_depth_decreased",
                depth,
                open_depth = open.open_depth,
                open_marker_len = open.marker_len,
                "fence state changed"
            );
        }
    }

    /// Emit the event describing what a fence-marker line did to the state.
    fn report_fence_marker(
        before: Option<FenceState>,
        after: Option<FenceState>,
        features: LineFeatures,
    ) {
        let marker_len = features.marker_len;
        match (before, after) {
            (Some(open), None) => debug!(
                transition = "matching_close",
                depth = features.depth,
                open_depth = open.open_depth,
                marker_len,
                open_marker_len = open.marker_len,
                "fence state changed"
            ),
            // A replacement is a close followed by an open on one line: the
            // line dropped below the old opener's depth and then opened a fresh
            // fence. Both states are `Some`, so without this arm the event would
            // read as "unchanged" and a subscriber filtering for state changes
            // would miss both halves of the transition.
            (Some(open), Some(next)) if next != open => debug!(
                transition = "replaced",
                reason = "depth_dropped_below_open_then_opened",
                depth = features.depth,
                open_depth = open.open_depth,
                marker_len,
                open_marker_len = open.marker_len,
                new_marker_len = next.marker_len,
                new_open_depth = next.open_depth,
                "fence state changed"
            ),
            (Some(open), Some(_)) if agrees_with_opener(open, features) => trace!(
                transition = "unchanged",
                reason = "closing_fence_has_info_string",
                depth = features.depth,
                open_depth = open.open_depth,
                marker_len,
                open_marker_len = open.marker_len,
                "fence marker did not change state"
            ),
            (Some(open), Some(_)) => trace!(
                transition = "unchanged",
                reason = "incompatible_active_opener",
                depth = features.depth,
                open_depth = open.open_depth,
                marker_len,
                open_marker_len = open.marker_len,
                "fence marker did not change state"
            ),
            (None, Some(_)) => debug!(
                transition = "open",
                depth = features.depth,
                open_depth = features.depth,
                marker_len,
                open_marker_len = marker_len,
                "fence state changed"
            ),
            (None, None) => {}
        }
    }

    /// Update the tracker from a source line, including any blockquote prefix.
    ///
    /// This compatibility boundary is intended for processing stages that
    /// receive raw Markdown rather than the prefix-stripped input used by
    /// `wrap_text`.
    ///
    /// # Examples
    ///
    /// ```
    /// use mdtablefix::wrap::FenceTracker;
    ///
    /// let mut tracker = FenceTracker::new();
    /// assert!(tracker.observe_line("> > ```rust"));
    /// assert!(tracker.in_fence(2));
    /// ```
    #[must_use]
    pub fn observe_line(&mut self, line: &str) -> bool {
        matches!(
            self.observe_source_line(line),
            FenceObservation::Opened | FenceObservation::InteriorMarker | FenceObservation::Closed
        )
    }

    /// Observe a complete source line and return only its state transition.
    ///
    /// This is the compact adapter for callers that need the transition but not
    /// the kernel's view of the line: [`Self::observe_source_fence`] returns an
    /// [`ObservedFence`], and this method discards its `features` field and
    /// keeps the [`FenceObservation`].
    pub(crate) fn observe_source_line(&mut self, line: &str) -> FenceObservation {
        self.observe_source_fence(line).observation
    }

    /// Observe a source line, returning the fence-state transition together with
    /// the kernel's view of the line.
    ///
    /// The line's blockquote prefix and fence marker are parsed exactly once and
    /// reused for the tracker update and for the returned kernel `features`, so
    /// callers need not parse the line again. `features` is absent only when the
    /// line is not fence-shaped, which is exactly the case where a caller that
    /// wants [`LineFeatures::prose`] must supply the depth itself.
    pub(crate) fn observe_source_fence(&mut self, line: &str) -> ObservedFence {
        let context = FenceLine::parse(line);
        let features = features_at_depth(context.depth, context.inner);
        let was_in_fence = self.in_fence(context.depth);
        self.observe_step(features, context.depth);
        let is_in_fence = self.in_fence(context.depth);
        let observation = match (features.is_some(), was_in_fence, is_in_fence) {
            (false, _, false) => FenceObservation::Outside,
            (false, _, true) => FenceObservation::InsideContent,
            (true, false, _) => FenceObservation::Opened,
            (true, true, true) => FenceObservation::InteriorMarker,
            (true, true, false) => FenceObservation::Closed,
        };
        ObservedFence {
            observation,
            features,
        }
    }

    /// Check whether the tracker is currently inside a fenced block.
    ///
    /// The answer is [`plan::fenced`]'s, not a restatement of it. The planner is
    /// proved against `spec_fenced`, and the driver's two routing answers are
    /// that specification read at the depths before and after a line — so routing
    /// a line through this function is what makes the specification's claim about
    /// the tracker true by construction rather than by inspection.
    #[must_use]
    pub fn in_fence(&self, current_depth: usize) -> bool {
        crate::fences::plan::fenced(self.state, current_depth)
    }

    /// Check fence state at the blockquote depth represented by a source line.
    ///
    /// # Examples
    ///
    /// ```
    /// use mdtablefix::wrap::FenceTracker;
    ///
    /// let mut tracker = FenceTracker::new();
    /// assert!(tracker.observe_line("> ```"));
    /// assert!(tracker.in_fence_for_line("> code"));
    /// assert!(!tracker.in_fence_for_line("outside the quote"));
    /// ```
    #[must_use]
    pub fn in_fence_for_line(&self, line: &str) -> bool {
        self.in_fence(FenceLine::parse(line).depth)
    }
}

#[cfg(test)]
#[path = "fence_property_tests.rs"]
mod property_tests;
