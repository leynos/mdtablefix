//! Numbered-candidate grammar and canonical marker preservation in context.

use vstd::prelude::*;
use crate::containment::Level;
use crate::list_spec::number;
use crate::block_spec::lazy_cut;
use crate::recognition::{recognise_numbered, starts_at_one};

verus! {
pub open spec fn one_at(body: Seq<u8>, i: int) -> bool {
    &&& 0 <= i && i + 1 < body.len()
    &&& forall|j: int| 0 <= j < i ==> body[j] == 48
    &&& body[i] == 49 && body[i + 1] == 46
}

pub open spec fn one(body: Seq<u8>) -> bool {
    exists|i: int| one_at(body, i)
}

pub proof fn lemma_one_at(body: Seq<u8>, i: int)
    requires 0 <= i <= body.len(),
        forall|j: int| 0 <= j < i ==> body[j] == 48,
        i < body.len() ==> body[i] != 48,
    ensures one(body) == (i + 1 < body.len() && body[i] == 49 && body[i + 1] == 46),
{
    if one(body) {
        let k = choose|k: int| one_at(body, k);
        if k < i { assert(body[k] == 48); }
        if k > i { assert(body[i] == 48); }
    } else {
        assert(!one_at(body, i));
    }
}

pub proof fn lemma_unpadded(body: Seq<u8>)
    requires body.len() > 0, body[0] != 48,
    ensures one(body) == (body.len() >= 2 && body[0] == 49 && body[1] == 46),
{
    lemma_one_at(body, 0);
}

pub open spec fn active(levels: Seq<Level>, depth: usize) -> bool {
    exists|i: int| 0 <= i < levels.len() && levels[i].depth == depth
}

pub open spec fn spec_recognise(s: Seq<Level>, d: usize, text: bool, one: bool) -> bool {
    if text && !active(s, d) { one } else { true }
}

pub proof fn lemma_recogniser_honours_interruption(s: Seq<Level>, d: usize)
    requires !active(s, d),
    ensures !spec_recognise(s, d, true, false),
{}

pub proof fn lemma_one_is_the_only_interrupter(s: Seq<Level>, d: usize, k: int, one: bool)
    requires lazy_cut(s, d, k), !active(s, d), spec_recognise(s, d, true, one),
    ensures one, number(s.take(k), d) == 1,
{
    if k > 0 {
        assert(s.take(k).last() == s[k - 1]);
        assert(s[k - 1].depth != d);
    }
}

/// A rejected candidate is copied unchanged. An accepted candidate uses
/// the counter at the depth left by the production outdent cut.
pub proof fn lemma_render_preserves_itemhood(s: Seq<Level>, d: usize, k: int, text: bool, one: bool)
    requires lazy_cut(s, d, k),
    ensures ({
        let item = spec_recognise(s, d, text, one);
        let rewritten_one = if item { number(s.take(k), d) == 1 } else { one };
        spec_recognise(s, d, text, rewritten_one) == item
    }),
{
    if text && !active(s, d) && one {
        lemma_one_is_the_only_interrupter(s, d, k, one);
    }
}

pub fn witness_text_context(chars: &[char], ctx: &crate::production_classify::ClassifyCtxKernel) {
    let c = crate::production_classify::classify_seq(chars, ctx);
    let text = crate::recognition::holds_text(c.class);
    let ghost class = crate::spec_classify(chars@, ctx@);
    assert(text == (class == crate::LineClass::ParagraphText || class == crate::LineClass::ListItem));
}

pub fn witness_numbered_candidates() {
    let mut levels = Vec::new();
    let evidence = [49u8, 50, 46, 32, 69, 118, 105, 100, 101, 110, 99, 101];
    let one = [49u8, 46, 32, 98];
    let two = [50u8, 46, 32, 98];
    let five = [53u8, 46, 32, 98];
    proof {
        lemma_unpadded(evidence@);
        lemma_unpadded(one@);
        lemma_unpadded(two@);
        lemma_unpadded(five@);
    }
    let text = recognise_numbered(&levels, 0, true, starts_at_one(&evidence));
    let opens = recognise_numbered(&levels, 0, true, starts_at_one(&one));
    assert(!text && opens);
    let sep = [32u8];
    reveal_with_fuel(crate::list_spec::advance, 2);
    assert(sep@.len() == 1 && sep@.last() == 32);
    assert(sep@.drop_last().len() == 0);
    let first = crate::containment::number_item(&mut levels, 0, &sep);
    assert(first == 1 && levels@[0].content == 3);
    let nested = recognise_numbered(&levels, 3, true, starts_at_one(&two));
    let sibling = recognise_numbered(&levels, 0, true, starts_at_one(&five));
    assert(levels@[0].depth == 0);
    assert(!nested && sibling);
    let second = crate::containment::number_item(&mut levels, 0, &sep);
    assert(second == 2 && levels@[0].content == 3);
}
}

verus! {
/// Exercise the scanner and the interruption decision on identical bytes.
pub fn witness_padded_numeric_one() {
    let levels: Vec<Level> = Vec::new();
    let first = [48u8, 48, 49, 46, 32];
    let tenth = [48u8, 49, 48, 46, 32];
    let zero = [48u8, 48, 48, 46, 32];
    let first_end = crate::marker::marker_end(&first);
    let tenth_end = crate::marker::marker_end(&tenth);
    let zero_end = crate::marker::marker_end(&zero);
    proof {
        lemma_one_at(first@, 2);
        lemma_one_at(tenth@, 1);
        assert(first@[2] != 48 && tenth@[1] != 48);
        assert(crate::marker_spec::marker(first@, 4));
        assert(crate::marker_spec::marker(tenth@, 4));
        crate::marker_spec::lemma_scan(zero@, 3);
        assert(!crate::marker_spec::positive(zero@, 3));
        if zero_end != 0 { assert(crate::marker_spec::marker(zero@, zero_end as int)); }
    }
    assert(first_end == 4 && tenth_end == 4 && zero_end == 0);
    let opens = recognise_numbered(&levels, 0, true, starts_at_one(&first));
    let lazy = recognise_numbered(&levels, 0, true, starts_at_one(&tenth));
    assert(opens && !lazy);
}
}
