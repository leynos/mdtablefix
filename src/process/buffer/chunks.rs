//! Production chunk transitions, shared with the Verus proof entry point.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../../verified_function_macros.rs");

/// Distinguishes an empty stream buffer from a pending table candidate.
///
/// `Buffering` is entered with the first table-shaped line and owns every
/// subsequent candidate line until `flush` returns the buffer to `Streaming`.
/// Keeping the payload in the active variant prevents a pending table run from
/// being represented independently from its mode.
#[cfg_attr(test, derive(Debug, Eq, PartialEq))]
pub(super) enum TableRun {
    /// No candidate table lines are pending.
    Streaming,
    /// Candidate table lines awaiting validation and possible reflow.
    Buffering(Vec<String>),
}

#[cfg(verus_keep_ghost)]
verus! {
    impl TableRun {
        pub(super) open spec fn pending(self) -> Seq<String> {
            match self {
                Self::Streaming => Seq::empty(),
                Self::Buffering(lines) => lines@,
            }
        }
    }

    pub(super) open spec fn released(run: Option<Vec<String>>) -> Seq<String> {
        match run {
            None => Seq::empty(),
            Some(lines) => lines@,
        }
    }
}

verified_kernel_function! {
/// Appends a line to the candidate. A streaming buffer starts a singleton run.
pub(super) fn push_line(state: &mut TableRun, line: String) -> ();
ensures(result => final(state).pending() == old(state).pending().push(line));
{
    match state {
        TableRun::Streaming => *state = TableRun::Buffering(vec![line]),
        TableRun::Buffering(lines) => lines.push(line),
    }
}
}

verified_kernel_function! {
/// Moves the candidate to the renderer exactly once. A second flush yields none.
pub(super) fn flush(state: &mut TableRun) -> Option<Vec<String>>;
ensures(result =>
    *final(state) == TableRun::Streaming,
    released(result) == old(state).pending(),
);
{
    let mut run = TableRun::Streaming;
    std::mem::swap(state, &mut run);
    match run {
        TableRun::Streaming => None,
        TableRun::Buffering(lines) => Some(lines),
    }
}
}

verified_kernel_function! {
/// Releases the trailing run, including an incomplete single-line table.
pub(super) fn finish(state: &mut TableRun) -> Option<Vec<String>>;
ensures(result =>
    final(state).pending().len() == 0,
    released(result) == old(state).pending(),
);
{ flush(state) }
}
