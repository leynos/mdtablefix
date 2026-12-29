//! Grammar of positive decimal markers and deterministic item transitions.

use vstd::prelude::*;
use crate::containment::Level;
use crate::list_spec::{number, numbered};
use crate::block_spec::lazy_cut;

verus! {
pub open spec fn positive(body: Seq<u8>, end: int) -> bool {
    exists|j: int| 0 <= j < end && body[j] != 48
}

pub open spec fn marker(body: Seq<u8>, k: int) -> bool {
    &&& 2 <= k <= body.len()
    &&& positive(body, k - 1)
    &&& forall|j: int| 0 <= j < k - 1 ==> 48 <= #[trigger] body[j] <= 57
    &&& body[k - 1] == 46
}

pub proof fn lemma_scan(body: Seq<u8>, i: int)
    requires 0 <= i <= body.len(),
        forall|j: int| 0 <= j < i ==> 48 <= #[trigger] body[j] <= 57,
        i < body.len() ==> !(48 <= body[i] <= 57),
    ensures forall|k: int| marker(body, k) <==>
        (k == i + 1 && i > 0 && i < body.len() && body[i] == 46 && positive(body, i)),
{
    assert forall|k: int| marker(body, k) implies
        (k == i + 1 && i > 0 && i < body.len() && body[i] == 46 && positive(body, i)) by {
        if k - 1 < i { assert(48 <= body[k - 1] <= 57); }
        if k - 1 > i { assert(48 <= body[i] <= 57); }
    }
}

pub open spec fn decimal(n: nat) -> Seq<u8>
    decreases n,
{
    if n == 0 { Seq::empty() } else { decimal(n / 10).push((48 + n % 10) as u8) }
}

pub open spec fn cut(s: Seq<Level>, d: usize) -> int {
    choose|k: int| lazy_cut(s, d, k)
}

pub proof fn lemma_cut(s: Seq<Level>, d: usize, k: int)
    requires lazy_cut(s, d, k),
    ensures cut(s, d) == k,
{
    let j = cut(s, d);
    assert(lazy_cut(s, d, j));
    if j < k { assert(s[k - 1].depth > d); }
    if k < j { assert(s[j - 1].depth > d); }
}

pub open spec fn next(s: Seq<Level>, d: usize) -> usize {
    number(s.take(cut(s, d)), d)
}

pub open spec fn item(s: Seq<Level>, d: usize, sep: Seq<u8>) -> Seq<Level> {
    numbered(s.take(cut(s, d)), d, sep)
}
}

verus! {
pub proof fn lemma_decimal(n: nat)
    requires n > 0,
    ensures decimal(n).len() == crate::list_spec::digits(n),
        decimal(n).len() > 0, 49 <= decimal(n)[0] <= 57,
        forall|j: int| 0 <= j < decimal(n).len() ==> 48 <= #[trigger] decimal(n)[j] <= 57,
        decimal(n).len() == 1 ==> decimal(n)[0] == 48 + n,
    decreases n,
{
    reveal_with_fuel(decimal, 2);
    reveal_with_fuel(crate::list_spec::digits, 2);
    if n >= 10 {
        lemma_decimal(n / 10);
        assert(decimal(n)[0] == decimal(n / 10)[0]);
    }
    assert forall|j: int| 0 <= j < decimal(n).len() implies 48 <= #[trigger] decimal(n)[j] <= 57 by {
        if j < decimal(n / 10).len() {
            assert(decimal(n)[j] == decimal(n / 10)[j]);
        } else {
            assert(decimal(n)[j] == 48 + n % 10);
        }
    }
}

pub open spec fn render(n: usize, tail: Seq<u8>) -> Seq<u8> {
    decimal(n as nat).push(46) + tail
}

/// The separator and content survive intact, even across a digit boundary.
pub proof fn lemma_render_preserves_event(n: usize, tail: Seq<u8>)
    requires n > 0,
    ensures marker(render(n, tail), decimal(n as nat).len() as int + 1),
        crate::recognition_spec::one(render(n, tail)) == (n == 1),
        render(n, tail).skip(decimal(n as nat).len() as int + 1) == tail,
{
    lemma_decimal(n as nat);
    let digits = decimal(n as nat);
    let body = render(n, tail);
    assert forall|j: int| 0 <= j < digits.len() implies body[j] == digits[j] by {}
    assert(body[digits.len() as int] == 46);
    assert(body[0] != 48);
    crate::recognition_spec::lemma_unpadded(body);
    assert(body.skip(digits.len() as int + 1) =~= tail);
    if n == 1 { reveal_with_fuel(decimal, 2); }
    if digits.len() >= 2 { assert(48 <= digits[1] <= 57); }
}
}

verus! {
/// Backwards pruning always has one cut, even on an empty stack.
pub proof fn lemma_cut_exists(s: Seq<Level>, d: usize)
    ensures lazy_cut(s, d, cut(s, d)),
    decreases s.len(),
{
    if s.len() == 0 || s.last().depth <= d {
        lemma_cut(s, d, s.len() as int);
    } else {
        lemma_cut_exists(s.drop_last(), d);
        let k = cut(s.drop_last(), d);
        assert forall|i: int| k <= i < s.len() implies s[i].depth > d by {
            if i < s.len() - 1 { assert(s[i] == s.drop_last()[i]); }
        }
        if k > 0 { assert(s[k - 1] == s.drop_last()[k - 1]); }
        lemma_cut(s, d, k);
    }
}

pub open spec fn bounded(s: Seq<Level>, count: nat) -> bool {
    &&& crate::list_spec::inv(s)
    &&& forall|i: int| 0 <= i < s.len() ==> s[i].next <= count + 1
}

pub proof fn lemma_item(s: Seq<Level>, d: usize, sep: Seq<u8>, count: nat)
    requires bounded(s, count), count + 1 < usize::MAX, d < usize::MAX,
    ensures bounded(item(s, d, sep), count + 1),
        1 <= next(s, d) <= count + 1,
        item(s, d, sep).last().next == next(s, d) + 1,
        item(s, d, sep).last().depth == d,
        forall|i: int| 0 <= i < s.len() && s[i].depth < d ==>
            i < item(s, d, sep).len() && item(s, d, sep)[i] == s[i],
{
    lemma_cut_exists(s, d);
    let k = cut(s, d);
    let pruned = s.take(k);
    let out = item(s, d, sep);
    let n = next(s, d);
    if k > 0 { assert(pruned.last() == s[k - 1]); }
    assert(1 <= n <= count + 1);
    let end = crate::list_spec::marker_end(d, n);
    assert(end > d);
    assert(crate::list_spec::content(d, n, sep) > d);
    assert(out.last().content > d);
    assert forall|i: int| 0 <= i < out.len() - 1 implies out[i] == s[i] && s[i].depth < d by {
        assert(pruned[i] == s[i]);
        if i < k - 1 { assert(s[i].depth < s[k - 1].depth); }
    }
    assert forall|i: int| 0 <= i < s.len() && s[i].depth < d implies
        i < out.len() && out[i] == s[i] by {
        if i >= k { assert(s[i].depth > d); }
    }
    assert forall|i: int, j: int| 0 <= i < j < out.len() implies out[i].depth < out[j].depth by {
        if j < out.len() - 1 { assert(s[i].depth < s[j].depth); }
    }
    assert forall|i: int| 0 <= i < out.len() implies
        out[i].depth < out[i].content && 0 < out[i].next <= count + 2 by {
        if i == out.len() - 1 { assert(out[i] == out.last()); }
    }
}
}
