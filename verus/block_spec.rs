//! Non-item event refinement, lazy continuation and list restart.

use vstd::prelude::*;
use crate::containment::{Block, Interrupt, Kind, Level};
use crate::list_spec::{inv, maximal, number};
use crate::LineClass;

verus! {
pub open spec fn kind(class: LineClass, quoted: bool, interruption: Option<Interrupt>) -> Kind {
    if !quoted && class == LineClass::AtxHeading { Kind::Heading }
    else if !quoted && class == LineClass::ThematicBreak { Kind::Break }
    else if let Some(reason) = interruption { Kind::Interrupt(reason) }
    else if class == LineClass::TableRow || class == LineClass::TableDelimiter { Kind::Table }
    else { Kind::Paragraph }
}

pub open spec fn interrupts(k: Kind) -> bool {
    matches!(k, Kind::Fence | Kind::Heading | Kind::Break | Kind::Interrupt(_))
}

pub open spec fn lazy_cut(s: Seq<Level>, c: usize, k: int) -> bool {
    &&& 0 <= k <= s.len()
    &&& k > 0 ==> s[k - 1].depth <= c
    &&& forall|i: int| k <= i < s.len() ==> s[i].depth > c
}

pub open spec fn spec_apply(s: Seq<Level>, b: Block, blank: bool, k: int) -> bool {
    if blank || interrupts(b.kind) { maximal(s, b.column, k) }
    else { lazy_cut(s, b.column, k) }
}

pub proof fn lemma_lazy_paragraph_continues(s: Seq<Level>, c: usize, k: int)
    requires lazy_cut(s, c, k),
    ensures inv(s) ==> inv(s.take(k)),
        forall|i: int| 0 <= i < s.len() && s[i].depth <= c ==> i < k && s.take(k)[i] == s[i],
{
    assert forall|i: int| 0 <= i < k implies s.take(k)[i] == s[i] by {}
}

pub proof fn lemma_interrupting_block_ends(s: Seq<Level>, b: Block, blank: bool, k: int)
    requires spec_apply(s, b, blank, k), interrupts(b.kind),
    ensures maximal(s, b.column, k),
{}

pub proof fn lemma_block_after_blank_ends(s: Seq<Level>, b: Block, k: int)
    requires spec_apply(s, b, true, k),
    ensures maximal(s, b.column, k),
{}

pub proof fn lemma_restart_at_one(s: Seq<Level>, b: Block, blank: bool, k: int, i: int)
    requires inv(s), spec_apply(s, b, blank, k), k <= i < s.len(),
    ensures number(s.take(k), s[i].depth) == 1,
{
    if k > 0 {
        assert(s.take(k).last() == s[k - 1]);
        assert(s[k - 1].depth < s[i].depth);
    }
}

pub fn lemma_block_event_carries_its_kind_and_column(
    chars: &[char], prefix: &[u8], ctx: &crate::production_classify::ClassifyCtxKernel,
    quoted: bool, interruption: Option<Interrupt>,
) {
    let c = crate::production_classify::classify_seq(chars, ctx);
    let col = crate::containment::prefix_width(prefix);
    let event = crate::containment::block_event(c.class, quoted, interruption, col);
    assert(event.column == crate::list_spec::width(prefix@));
    assert(event.kind == kind(crate::spec_classify(chars@, ctx@), quoted, interruption));
}
}

verus! {
/// Execute an item, a block and the next margin item in the shared kernel.
fn after_block(block: Block, blank: bool) -> (result: usize)
    ensures result == if (blank || interrupts(block.kind)) && block.column < 3 { 1usize } else { 2usize },
{
    let mut levels = Vec::new();
    let sep = [32u8];
    reveal_with_fuel(crate::list_spec::advance, 2);
    assert(sep@.len() == 1 && sep@.last() == 32);
    assert(sep@.drop_last().len() == 0);
    let first = crate::containment::number_item(&mut levels, 0, &sep);
    let ghost before = levels@;
    assert(first == 1 && before.len() == 1);
    assert(before[0].content == 3 && before[0].depth == 0 && before[0].next == 2);
    let k = crate::containment::apply_block(&mut levels, block, blank);
    if k == 0 {
        assert(levels@.len() == 0);
        assert(blank || interrupts(block.kind)) by {
            if lazy_cut(before, block.column, 0) { assert(before[0].depth > block.column); }
        }
        assert(block.column < 3);
    } else {
        assert(k == 1 && levels@[0] == before[0]);
        assert(blank || interrupts(block.kind) ==> before[0].content <= block.column);
    }
    crate::containment::number_item(&mut levels, 0, &sep)
}

pub fn witness_block_restarts() {
    let fence = after_block(Block { column: 0, kind: Kind::Fence }, true);
    let nested = after_block(Block { column: 3, kind: Kind::Fence }, true);
    let bullet = after_block(Block { column: 0, kind: Kind::Interrupt(Interrupt::Bullet) }, false);
    let lazy = after_block(Block { column: 0, kind: Kind::Paragraph }, false);
    let row = crate::containment::block_event(LineClass::TableRow, false, None, 0);
    let table = after_block(row, true);
    assert(fence == 1 && bullet == 1 && table == 1);
    assert(nested == 2 && lazy == 2);
}
}
