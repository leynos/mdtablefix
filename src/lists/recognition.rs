//! Paragraph-interruption decisions for a numbered candidate.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use super::containment::Level;
#[cfg(not(verus_keep_ghost))]
use crate::classify_kernel::LineClass;
#[cfg(verus_keep_ghost)]
use crate::production_classify::LineClass;

include!("../verified_kernel_macros.rs");

verified_loop_function! {
/// A positive marker of numeric value one can interrupt a paragraph.
/// For example, `001. text` qualifies and `010. text` does not.
pub(super) fn starts_at_one(body: &[u8]) -> bool;
ensures(result => result == crate::recognition_spec::one(body@));
before { let mut i = 0usize; }
while (i < body.len() && body[i] == 48) invariant(
    i <= body@.len(),
    forall|j: int| 0 <= j < i ==> body@[j] == 48,
) decreases(body.len() - i) {
    i += 1;
}
proof_after { crate::recognition_spec::lemma_one_at(body@, i as int); }
after { body.len() - i >= 2 && body[i] == 49 && body[i + 1] == 46 }
}

verified_loop_function! {
/// Check for a marker at this exact depth, including outer levels when
/// returning from a nested item.
pub(super) fn has_list_at(levels: &[Level], depth: usize) -> bool;
ensures(result => result == crate::recognition_spec::active(levels@, depth));
before { let mut i = 0usize; }
while (i < levels.len() && levels[i].depth != depth) invariant(
    i <= levels@.len(),
    forall|j: int| 0 <= j < i ==> levels@[j].depth != depth,
) decreases(levels.len() - i) {
    i += 1;
}
proof_after {
    if i < levels.len() {
        assert(levels@[i as int].depth == depth);
    }
}
after { i < levels.len() }
}

verified_kernel_function! {
/// Decide whether a numbered candidate is an item. A non-one marker
/// after text may resume an active list but cannot open a new one.
pub(super) fn recognise_numbered(levels: &[Level], depth: usize, prev_text: bool, one: bool) -> bool;
ensures(result => result == crate::recognition_spec::spec_recognise(levels@, depth, prev_text, one));
{
    !prev_text || one || has_list_at(levels, depth)
}
}

verified_kernel_function! {
/// A bullet's first line holds paragraph text too, so `- text` followed
/// immediately by `12. Evidence` does not start a fresh ordered list.
pub(super) fn holds_text(class: LineClass) -> bool;
ensures(result => result == (class == LineClass::ParagraphText || class == LineClass::ListItem));
{
    matches!(class, LineClass::ParagraphText | LineClass::ListItem)
}
}
