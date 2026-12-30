//! Executable byte scans and edit decisions shared by Cargo and Verus.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../../verified_kernel_macros.rs");

#[cfg(verus_keep_ghost)]
verus! {
/// Odd length of the trailing backslash sequence in a scanned prefix.
pub open spec fn odd(bytes: Seq<u8>, start: int, end: int) -> bool
    decreases end - start
{
    end > start && bytes[end - 1] == 92 && !odd(bytes, start, end - 1)
}
}

verified_kernel_function! {
/// Toggle on a backslash and clear on every other byte.
pub fn advance_escape(escaped: bool, byte: u8) -> bool;
ensures(out => out == (byte == 92 && !escaped));
{
    byte == b'\\' && !escaped
}
}

verified_loop_function! {
/// Find the first tick in the suffix, or the end, carrying escape parity.
pub fn locate_tick(bytes: &[u8], start: usize) -> (usize, bool);
requires(start <= bytes@.len());
ensures(out =>
    start <= out.0 <= bytes@.len(),
    out.0 < bytes@.len() ==> bytes@[out.0 as int] == 96,
    forall|i: int| start <= i < out.0 ==> bytes@[i] != 96,
    out.1 == odd(bytes@, start as int, out.0 as int),
);
before {
    let mut index = start;
    let mut escaped = false;
}
while (index < bytes.len() && bytes[index] != b'`') invariant(
    start <= index <= bytes@.len(),
    forall|i: int| start <= i < index ==> bytes@[i] != 96,
    escaped == odd(bytes@, start as int, index as int),
) decreases(bytes@.len() - index) {
    escaped = advance_escape(escaped, bytes[index]);
    index += 1;
}
after {
    (index, escaped)
}
}

verified_loop_function! {
/// Consume the longest tick sequence at an opener, including an escaped suffix.
pub fn tick_end(bytes: &[u8], start: usize) -> usize;
requires(start < bytes@.len(), bytes@[start as int] == 96);
ensures(out =>
    start < out <= bytes@.len(),
    forall|i: int| start <= i < out ==> bytes@[i] == 96,
    out < bytes@.len() ==> bytes@[out as int] != 96,
);
before {
    let mut index = start + 1;
}
while (index < bytes.len() && bytes[index] == b'`') invariant(
    start < index <= bytes@.len(),
    forall|i: int| start <= i < index ==> bytes@[i] == 96,
) decreases(bytes@.len() - index) {
    index += 1;
}
after {
    index
}
}

verified_kernel_function! {
/// A literal closing run must match the opening width exactly.
pub fn literal_close(width: usize, held: usize, escaped: bool) -> bool;
ensures(out => out == (width == held && !escaped));
{
    width == held && !escaped
}
}

verified_kernel_function! {
/// Only a synthetic ASCII space at a selected content edge may be removed.
pub fn trim_edge(bytes: &[u8], bounds: (usize, usize), at: usize, synthetic: bool) -> bool;
ensures(out =>
    out ==> synthetic && bounds.0 <= at < bounds.1 <= bytes@.len()
        && bytes@[at as int] == 32 && (at == bounds.0 || at + 1 == bounds.1),
);
{
    synthetic && bounds.0 <= at && at < bounds.1 && bounds.1 <= bytes.len()
        && bytes[at] == b' ' && (at == bounds.0 || at + 1 == bounds.1)
}
}

verified_kernel_function! {
/// Exhaust the suffix or return the first complete run with escape parity.
///
/// A cursor starts outside a run and before the whole escape prefix. The
/// next cursor is immediately after an ASCII tick, so it satisfies the same
/// entry condition. On UTF-8 input a tick and the byte after it are scalar
/// boundaries.
pub fn scan_run(bytes: &[u8], cursor: usize) -> Option<(usize, usize, bool)>;
requires(
    cursor <= bytes@.len(),
    cursor > 0 ==> bytes@[cursor - 1] != 92,
    0 < cursor < bytes@.len() ==> bytes@[cursor - 1] != 96 || bytes@[cursor as int] != 96,
);
ensures(out =>
    match out {
        None => forall|i: int| cursor <= i < bytes@.len() ==> bytes@[i] != 96,
        Some((start, end, escaped)) => {
            &&& cursor <= start < end <= bytes@.len()
            &&& forall|i: int| cursor <= i < start ==> bytes@[i] != 96
            &&& forall|i: int| start <= i < end ==> bytes@[i] == 96
            &&& start > 0 ==> bytes@[start - 1] != 96
            &&& end < bytes@.len() ==> bytes@[end as int] != 96
            &&& bytes@[end - 1] == 96
            &&& escaped == odd(bytes@, cursor as int, start as int)
        },
    },
);
{
    let (start, escaped) = locate_tick(bytes, cursor);
    if start == bytes.len() {
        None
    } else {
        let end = tick_end(bytes, start);
        Some((start, end, escaped))
    }
}
}
