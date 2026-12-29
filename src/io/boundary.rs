//! Document boundary decisions shared by the reader and the verifier.
//!
//! The byte view keeps UTF-8 payload opaque. The only recognised sequences
//! are the leading mark and the two ASCII terminators.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../verified_kernel_macros.rs");

verified_kernel_function! {
/// Prefer CRLF only for a strict majority. A 1–1 tie selects LF.
pub(super) fn prefers_crlf(pairs: usize, singles: usize) -> bool;
ensures(result => result == crate::boundary_spec::majority(pairs as nat, singles as nat));
{ pairs > singles }
}

verified_loop_function! {
/// Count exactly one leading UTF-8 mark. Two adjacent marks still consume three bytes.
pub(super) fn mark_len(bytes: &[u8]) -> usize;
ensures(result => result == crate::boundary_spec::offset(bytes@));
before {
    if bytes.len() < 3 {
        return 0;
    }
    let mark = [0xefu8, 0xbbu8, 0xbfu8];
    let mut matched = 0;
}
while (matched < mark.len()) invariant(
    bytes.len() >= 3,
    mark@ == crate::boundary_spec::mark(),
    matched <= 3,
    forall|i: int| 0 <= i < matched ==> bytes@[i] == mark@[i],
) decreases(3 - matched) {
    if bytes[matched] != mark[matched] {
        return 0;
    }
    matched += 1;
}
after { matched }
}

verified_loop_function! {
/// Count CRLF pairs and lone feeds separately. For example, a CRLF followed
/// by an LF returns one vote for each style.
pub(super) fn votes(bytes: &[u8]) -> (usize, usize);
ensures(result =>
    result.0 == crate::boundary_spec::count(bytes@, true),
    result.1 == crate::boundary_spec::count(bytes@, false),
);
before {
    let mut cursor = 0usize;
    let mut feeds = 0usize;
    let mut pairs = 0usize;
}
ghost_before {
    let ghost mut start = 0int;
    proof { assert(bytes@.skip(0) =~= bytes@); }
}
while (cursor < bytes.len()) invariant(
    0 <= start <= cursor <= bytes.len(),
    pairs <= feeds <= cursor,
    crate::boundary_spec::first_lf(bytes@.skip(start))
        == cursor - start + crate::boundary_spec::first_lf(bytes@.skip(cursor as int)),
    crate::boundary_spec::count(bytes@, true)
        == pairs + crate::boundary_spec::count(bytes@.skip(start), true),
    crate::boundary_spec::count(bytes@, false)
        == feeds - pairs + crate::boundary_spec::count(bytes@.skip(start), false),
    start > 0 ==> bytes@[start - 1] == 10,
) decreases(bytes.len() - cursor) {
    if bytes[cursor] == b'\n' {
        feeds += 1;
        if cursor > 0 && bytes[cursor - 1] == b'\r' {
            pairs += 1;
        }
    }
    cursor += 1;
}
proof_loop {
    let i = cursor - 1;
    let tail = bytes@.skip(i);
    assert(tail[0] == bytes@[i]);
    assert(tail.skip(1) =~= bytes@.skip(cursor as int));
    if bytes@[i] == 10 {
        let line = bytes@.skip(start);
        assert(crate::boundary_spec::first_lf(line) == i - start);
        assert(line.skip(i - start + 1) =~= bytes@.skip(cursor as int));
        assert(crate::boundary_spec::pair(line, i - start)
            == (i > 0 && bytes@[i - 1] == 13));
        start = cursor as int;
    }
}
proof_after {
    assert(bytes@.skip(cursor as int).len() == 0);
    assert(crate::boundary_spec::first_lf(bytes@.skip(start)) == bytes@.skip(start).len());
}
after { (pairs, feeds - pairs) }
}
