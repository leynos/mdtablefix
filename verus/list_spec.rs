//! Independent longest-prefix specification for ordered-list block transitions.

use vstd::prelude::*;
use crate::containment::Level;

verus! {

pub open spec fn inv(s: Seq<Level>) -> bool {
    &&& forall|i: int| 0 <= i < s.len() ==> s[i].depth < s[i].content && s[i].next > 0
    &&& forall|i: int, j: int| 0 <= i < j < s.len() ==> s[i].depth < s[j].depth
}

pub open spec fn maximal(s: Seq<Level>, column: usize, k: int) -> bool {
    &&& 0 <= k <= s.len()
    &&& forall|i: int| 0 <= i < k ==> s[i].content <= column
    &&& k < s.len() ==> s[k].content > column
}

pub proof fn lemma_block_ends_uncontaining(s: Seq<Level>, column: usize, k: int)
    requires maximal(s, column, k),
    ensures inv(s) ==> inv(s.take(k)),
        forall|j: int| k < j <= s.len() ==> !maximal(s, column, j),
{
    assert forall|j: int| k < j <= s.len() implies !maximal(s, column, j) by {
        assert(s[k].content > column);
    }
    assert forall|i: int| 0 <= i < k implies s.take(k)[i] == s[i] by {}
}

pub proof fn lemma_nested_block_preserves_outer(s: Seq<Level>, column: usize, k: int, i: int)
    requires maximal(s, column, k), 0 <= i < k,
    ensures s.take(k)[i].next == s[i].next, s.take(k)[i].content == s[i].content,
{}

pub proof fn lemma_margin_block_clears(s: Seq<Level>, k: int)
    requires inv(s), maximal(s, 0, k),
    ensures k == 0,
{
    if k > 0 { assert(s[0].content > 0); }
}
}

verus! {
pub open spec fn width(prefix: Seq<u8>) -> int
    decreases prefix.len(),
{
    if prefix.len() == 0 { 0 } else {
        let b = prefix.last();
        let delta: int = if b == 9 { 4 } else if 128 <= b < 192 { 0 } else { 1 };
        vstd::math::min(usize::MAX as int, width(prefix.drop_last()) + delta)
    }
}

pub fn witness_classified_block_event(chars: &[char], prefix: &[u8], ctx: &crate::production_classify::ClassifyCtxKernel)
    requires crate::spec_classify(chars@, ctx@) == crate::LineClass::AtxHeading || crate::spec_classify(chars@, ctx@) == crate::LineClass::ThematicBreak,
{
    let classified = crate::production_classify::classify_seq(chars, ctx);
    let col = crate::containment::prefix_width(prefix);
    let event = crate::containment::classified_block(classified.class, false, col);
    assert(event == Some(width(prefix@) as usize));
}
}

verus! {
/// Execute the literal containment histories through the production kernels.
pub fn witness_containment() {
    let sep = [32u8];
    reveal_with_fuel(advance, 2);
    assert(sep@.len() == 1 && sep@.last() == 32);
    assert(sep@.drop_last().len() == 0);
    let mut levels = Vec::new();
    let first = crate::containment::number_item(&mut levels, 0, &sep);
    let second = crate::containment::number_item(&mut levels, 0, &sep);
    assert(first == 1 && second == 2 && levels@[0].content == 3);
    let unchanged = crate::containment::end_lists_at(&mut levels, 3);
    assert(unchanged == 1);
    let third = crate::containment::number_item(&mut levels, 0, &sep);
    assert(third == 3);
    let ghost before_clear = levels@;
    assert(before_clear[0].content == 3);
    let cleared = crate::containment::end_lists_at(&mut levels, 2);
    if cleared > 0 { assert(before_clear[0].content <= 2); }
    assert(cleared == 0);
    let restarted = crate::containment::number_item(&mut levels, 0, &sep);
    assert(restarted == 1);
    let ghost before_margin = levels@;
    assert(before_margin[0].content == 3);
    let margin = crate::containment::end_lists_at(&mut levels, 0);
    if margin > 0 { assert(before_margin[0].content <= 0); }
    assert(margin == 0);
    let outer = crate::containment::number_item(&mut levels, 0, &sep);
    let inner = crate::containment::number_item(&mut levels, 3, &sep);
    assert(outer == 1 && inner == 1);
    let ghost pair = levels@;
    assert(pair[0].content == 3 && pair[1].content == 6);
    let count = crate::containment::end_lists_at(&mut levels, 3);
    if count > 1 { assert(pair[1].content <= 3); }
    assert(count == 1);
    let again = crate::containment::number_item(&mut levels, 3, &sep);
    assert(again == 1);
    let _ = levels.pop();
    let resumed = crate::containment::number_item(&mut levels, 0, &sep);
    assert(resumed == 2);
}
}

verus! {
pub open spec fn digits(n: nat) -> nat
    decreases n,
{
    if n < 10 { 1 } else { 1 + digits(n / 10) }
}

pub open spec fn marker_end(depth: usize, number: usize) -> int {
    vstd::math::min(usize::MAX as int, depth + digits(number as nat) + 1)
}

pub open spec fn advance(start: int, sep: Seq<u8>) -> int
    decreases sep.len(),
{
    if sep.len() == 0 { start } else {
        let prev = advance(start, sep.drop_last());
        vstd::math::min(usize::MAX as int, prev + if sep.last() == 9 { 4 - prev % 4 } else { 1 })
    }
}

pub open spec fn content(depth: usize, number: usize, sep: Seq<u8>) -> int {
    let end = marker_end(depth, number);
    let next = advance(end, sep);
    if end < next <= end + 4 { next } else { vstd::math::min(usize::MAX as int, end + 1) }
}

pub fn witness_narrowed_marker() {
    let sep = [32u8];
    reveal_with_fuel(advance, 2);
    assert(sep@.len() == 1 && sep@.last() == 32);
    assert(sep@.drop_last().len() == 0);
    let column = crate::containment::item_column(0, 2, &sep);
    assert(column == 3);
}
}

verus! {
pub open spec fn number(s: Seq<Level>, depth: usize) -> usize {
    if s.len() > 0 && s.last().depth == depth { s.last().next } else { 1 }
}

pub open spec fn numbered(s: Seq<Level>, depth: usize, sep: Seq<u8>) -> Seq<Level> {
    let base = if s.len() > 0 && s.last().depth == depth { s.drop_last() } else { s };
    base.push(Level {
        depth,
        content: content(depth, number(s, depth), sep) as usize,
        next: vstd::math::min(usize::MAX as int, number(s, depth) + 1) as usize,
    })
}
}
