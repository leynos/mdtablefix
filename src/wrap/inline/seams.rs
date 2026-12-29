//! Production run boundaries and rendering limits shared with Verus.
//!
//! Each edge pair states whether the first and last scalar are solid.
//! The tokenizer adapter owns Unicode classification and nonempty fragments.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../../verified_kernel_macros.rs");

#[cfg(verus_keep_ghost)]
verus! {
/// A seam consists of the previous fragment's end and the next one's start.
pub open spec fn solid_seam(edges: Seq<(bool, bool)>, i: int) -> bool {
    edges[i - 1].1 && edges[i].0
}
}

verified_kernel_function! {
/// Join two solid edges. A leading space on the right permits a break.
pub(super) fn touches(left: bool, right: bool) -> bool;
ensures(result => result == (left && right));
{ left && right }
}

verified_loop_function! {
/// Find the exclusive end of the run at start. For example, two solid
/// fragments followed by a whitespace fragment produce the endpoint two.
pub(super) fn run_end(edges: &[(bool, bool)], start: usize) -> usize;
requires(start < edges@.len());
ensures(result =>
    start < result <= edges@.len(),
    result < edges@.len() ==> !edges@[result - 1].1 || !edges@[result as int].0,
    forall|i: int| start < i < result ==> #[trigger] solid_seam(edges@, i),
);
before { let mut end = start + 1; }
while (end < edges.len()) invariant(
    start < end <= edges@.len(),
    forall|i: int| start < i < end ==> #[trigger] solid_seam(edges@, i),
) decreases(edges@.len() - end) {
    if !touches(edges[end - 1].1, edges[end].0) {
        return end;
    }
    end += 1;
}
after { end }
}

verified_loop_function! {
/// Return the byte length to render. A broken line loses its entire ASCII
/// space suffix, while a final line keeps any authored hard break.
pub(super) fn render_end(bytes: &[u8], final_line: bool) -> usize;
ensures(result =>
    result <= bytes@.len(),
    final_line ==> result == bytes@.len(),
    !final_line && result > 0 ==> bytes@[result - 1] != 32,
    forall|i: int| result <= i < bytes@.len() ==> bytes@[i] == 32,
);
before { let mut end = bytes.len(); }
while (!final_line && end > 0 && bytes[end - 1] == b' ') invariant(
    end <= bytes@.len(),
    final_line ==> end == bytes@.len(),
    forall|i: int| end <= i < bytes@.len() ==> bytes@[i] == 32,
) decreases(end) {
    end -= 1;
}
after { end }
}

#[cfg(verus_keep_ghost)]
verus! {
/// A solid slash-to-code seam and a leading-space reference are both reachable.
proof fn lemma_source_seams_are_live() {
    let edges = seq![(true, true), (true, true), (false, true)];
    assert(solid_seam(edges, 1));
    assert(!solid_seam(edges, 2));
}

/// Moving the cut to a run endpoint preserves both pieces of the input.
proof fn lemma_run_partition<T>(fragments: Seq<T>, first: int, last: int)
    requires 0 <= first < last <= fragments.len(),
    ensures
        fragments.take(first) + fragments.subrange(first, last) == fragments.take(last),
        fragments.take(last) + fragments.skip(last) == fragments,
{
    assert(fragments.take(first) + fragments.subrange(first, last) =~= fragments.take(last));
    assert(fragments.take(last) + fragments.skip(last) =~= fragments);
}
}
