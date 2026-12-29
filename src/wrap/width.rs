//! Width decisions for the wrapping pipeline.
//!
//! The table renderer already owns the trusted whole-string measurement.
//! Only widths of complete, whitespace-separated fragments are additive.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::production_table::{display_width as measure, model::width};
#[cfg(not(verus_keep_ghost))]
pub(super) use crate::table::canonical::display_width as measure;

include!("../verified_kernel_macros.rs");

verified_kernel_function! {
/// Remaining columns after indentation. For example, 2 minus 3 leaves zero.
pub(super) fn remaining(limit: usize, used: usize) -> usize;
ensures(result => result == if used <= limit { limit - used } else { 0int });
{ limit.saturating_sub(used) }
}

verified_kernel_function! {
/// The line fitter always receives at least one column, even at width zero.
pub(super) fn available(limit: usize, indent: usize) -> usize;
ensures(result => result == if indent < limit { limit - indent } else { 1int });
{
    let rest = remaining(limit, indent);
    if rest == 0 { 1 } else { rest }
}
}

verified_kernel_function! {
/// A link follows a full or one-column-short line, never an overfull one.
pub(super) fn near_full(columns: usize, limit: usize) -> bool;
ensures(result => result == (columns <= limit && limit <= columns + 1));
{ columns <= limit && remaining(limit, columns) <= 1 }
}

verified_kernel_function! {
/// Equality fits. For instance a two-column glyph fits a two-column line.
pub(super) fn fits(columns: usize, limit: usize) -> bool;
ensures(result => result == (columns <= limit));
{ columns <= limit }
}

verified_kernel_function! {
/// Test a carry without constructing its potentially overflowing sum.
/// Adding one column to a full maximum-width line must fail.
pub(super) fn fits_carry(used: usize, carry: usize, limit: usize) -> bool;
ensures(result => result == (used + carry <= limit));
{ fits(used, limit) && fits(carry, remaining(limit, used)) }
}

verified_kernel_function! {
/// A code tail carried over a literal space must reserve the space too.
/// Two one-column words fit three columns, but cannot fit two.
pub(super) fn fits_spaced(used: usize, carry: usize, limit: usize) -> bool;
ensures(result => result == (used + 1 + carry <= limit));
{ limit > 0 && fits_carry(used, carry, limit - 1) }
}

verified_kernel_function! {
/// Accumulate cached widths with saturation at `usize::MAX`.
/// Saturation exceeds the textwrap limit only when that limit is smaller than
/// `usize::MAX`. On 32-bit targets its `u32::MAX` cap equals `usize::MAX`, so
/// this operation alone cannot reject an unrepresentable total at that limit.
pub(super) fn extend(columns: usize, next: usize) -> usize;
ensures(result =>
    columns + next <= usize::MAX ==> result == columns + next,
    columns + next > usize::MAX ==> result == usize::MAX,
    result == cached_sum(columns, next),
);
{ columns.saturating_add(next) }
}

#[cfg(verus_keep_ghost)]
verus! {
/// The cache never wraps through zero.
pub open spec fn cached_sum(columns: usize, next: usize) -> int {
    if columns + next <= usize::MAX { columns + next } else { usize::MAX as int }
}

/// Concatenate the first n parts without assuming additive display width.
pub open spec fn joined(parts: Seq<&str>, n: int) -> Seq<char>
    decreases n
{
    if n <= 0 { seq![] } else { joined(parts, n - 1) + parts[n - 1]@ }
}
}

verified_loop_function! {
/// Assemble a complete candidate before measuring a potentially tight join.
/// For example, joining a base emoji to its modifier can change its width.
fn candidate(parts: &[&str]) -> String;
ensures(result => result@ == joined(parts@, parts@.len() as int));
before {
    let mut line = String::new();
    let mut i = 0;
}
while (i < parts.len()) invariant(
    i <= parts@.len(),
    line@ == joined(parts@, i as int),
) decreases(parts@.len() - i) {
    line.push_str(parts[i]);
    i += 1;
}
after { line }
}

verified_kernel_function! {
/// Measure the exact candidate, including any synthetic join space.
pub(super) fn joined_width(parts: &[&str]) -> usize;
ensures(result => result as nat == width(joined(parts@, parts@.len() as int)));
{ measure(candidate(parts).as_str()) }
}

#[cfg(verus_keep_ghost)]
verus! {
/// Cached measurements can cross a documented additive seam. The library's
/// behaviour at that seam is an explicit premise, never a global width law.
proof fn lemma_cache_step(
    left: Seq<char>, right: Seq<char>, cached: usize, next: usize, limit: usize,
)
    requires
        limit < usize::MAX,
        cached as nat == width(left),
        next as nat == width(right),
        width(left + right) == width(left) + width(right),
    ensures
        width(left + right) <= usize::MAX ==>
            cached_sum(cached, next) == width(left + right),
        cached_sum(cached, next) <= limit <==> width(left + right) <= limit,
{
}
}
