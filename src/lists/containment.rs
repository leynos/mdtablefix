//! Prefix selection for blocks in nested ordered lists.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../verified_kernel_macros.rs");

/// One stack entry keeps its numbering and containment facts inseparable.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub struct Level {
    /// Column of the first marker digit.
    pub depth: usize,
    /// First content column after the emitted marker.
    pub content: usize,
    /// Number to emit on the next visit.
    pub next: usize,
}

verified_loop_function! {
/// Keep the longest containing prefix. At column three, levels with content
/// columns three and six leave just the outer level active.
pub(super) fn retained(levels: &[Level], column: usize) -> usize;
ensures(result =>
    crate::list_spec::maximal(levels@, column, result as int),
    crate::list_spec::inv(levels@) ==> crate::list_spec::inv(levels@.take(result as int)),
);
before { let mut count = 0usize; }
while (count < levels.len() && levels[count].content <= column) invariant(
    count <= levels@.len(),
    forall|i: int| 0 <= i < count ==> levels@[i].content <= column,
) decreases(levels.len() - count) {
    count += 1;
}
proof_after {
    crate::list_spec::lemma_block_ends_uncontaining(levels@, column, count as int);
}
after { count }
}

#[cfg(not(verus_keep_ghost))]
use crate::classify_kernel::{LineClass, consumers::is_table_class};
#[cfg(verus_keep_ghost)]
use crate::production_classify::{LineClass, consumers::is_table_class};

verified_kernel_function! {
/// A heading or break outside a quote carries its original absolute column.
/// For example, a break at column three produces `Some(3)`.
pub(super) fn classified_block(class: LineClass, quoted: bool, column: usize) -> Option<usize>;
ensures(result => result == if !quoted && matches!(class, LineClass::AtxHeading | LineClass::ThematicBreak) {
    Some(column)
} else {
    None
});
{
    if quoted {
        return None;
    }
    match class {
        LineClass::AtxHeading | LineClass::ThematicBreak => Some(column),
        _ => None,
    }
}
}

verified_loop_function! {
/// Measure a UTF-8 whitespace prefix, counting each scalar once and tabs
/// as four columns. A space followed by a tab therefore occupies five columns.
pub(super) fn prefix_width(bytes: &[u8]) -> usize;
ensures(result => result == crate::list_spec::width(bytes@));
before {
    let mut index = 0usize;
    let mut width = 0usize;
}
while (index < bytes.len()) invariant(
    index <= bytes@.len(),
    width == crate::list_spec::width(bytes@.take(index as int)),
) decreases(bytes.len() - index) {
    let byte = bytes[index];
    let increment = match byte { 9 => 4, 128..=191 => 0, _ => 1 };
    width = width.saturating_add(increment);
    index += 1;
}
proof_loop {
    let part = bytes@.take(index as int);
    assert(part.drop_last() =~= bytes@.take(index - 1));
    assert(part.last() == bytes@[index - 1]);
}
proof_after { assert(bytes@.take(index as int) =~= bytes@); }
after { width }
}

verified_kernel_function! {
/// Remove the uncontained suffix, retaining counters and columns together.
/// For example, a margin block removes all valid levels.
pub(super) fn end_lists_at(levels: &mut Vec<Level>, column: usize) -> usize;
ensures(result =>
    crate::list_spec::maximal(old(levels)@, column, result as int),
    final(levels)@ == old(levels)@.take(result as int),
    crate::list_spec::inv(old(levels)@) ==> crate::list_spec::inv(final(levels)@),
);
{
    let keep = retained(levels.as_slice(), column);
    levels.truncate(keep);
    keep
}
}

verified_loop_function! {
/// Measure the marker that will be written, including its dot. For example,
/// item nine has two marker columns even when the source spelled it as ten.
fn marker_width(number: usize) -> usize;
ensures(result => result == crate::list_spec::digits(number as nat) + 1);
before {
    let mut remaining = number;
    let mut width = 2usize;
}
while (remaining >= 10) invariant(
    width + crate::list_spec::digits(remaining as nat) == crate::list_spec::digits(number as nat) + 2,
    width <= usize::MAX - remaining || width == 2,
) decreases(remaining) {
    remaining /= 10;
    width += 1;
}
proof_loop {
    reveal_with_fuel(crate::list_spec::digits, 2);
}
after { width }
}

verified_loop_function! {
/// Compute the emitted item's content column on Markdown space/tab separators.
/// A tab after the first two marker columns takes the content to column four.
pub(super) fn item_column(depth: usize, number: usize, sep: &[u8]) -> usize;
ensures(result => result == crate::list_spec::content(depth, number, sep@));
before {
    let marker_end = depth.saturating_add(marker_width(number));
    let mut column = marker_end;
    let mut index = 0usize;
}
while (index < sep.len()) invariant(
    index <= sep@.len(),
    marker_end == crate::list_spec::marker_end(depth, number),
    marker_end <= column,
    column == crate::list_spec::advance(marker_end as int, sep@.take(index as int)),
) decreases(sep.len() - index) {
    let advance_by = if sep[index] == 9 { 4 - column % 4 } else { 1 };
    column = column.saturating_add(advance_by);
    index += 1;
}
proof_loop {
    let part = sep@.take(index as int);
    assert(part.drop_last() =~= sep@.take(index - 1));
    assert(part.last() == sep@[index - 1]);
}
proof_after { assert(sep@.take(index as int) =~= sep@); }
after {
    if column == marker_end || column - marker_end > 4 {
        marker_end.saturating_add(1)
    } else {
        column
    }
}
}

verified_kernel_function! {
/// Number an item after pruning deeper markers. For example, a new nested
/// depth starts at one and leaves the outer counter untouched.
pub(super) fn number_item(levels: &mut Vec<Level>, depth: usize, sep: &[u8]) -> usize;
ensures(result =>
    result == crate::list_spec::number(old(levels)@, depth),
    final(levels)@ == crate::list_spec::numbered(old(levels)@, depth, sep@),
);
{
    let mut current = 1usize;
    if !levels.is_empty() && levels[levels.len() - 1].depth == depth {
        current = levels[levels.len() - 1].next;
        let _ = levels.pop();
    }
    levels.push(Level {
        depth,
        content: item_column(depth, current, sep),
        next: current.saturating_add(1),
    });
    current
}
}

/// Extra paragraph-interruption facts supplied by the source recogniser.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub enum Interrupt {
    /// Non-empty bullet item.
    Bullet,
    /// Block quote.
    Quote,
    /// Interrupting HTML block, types one through six.
    Html,
}

/// Structural reason for visiting a non-item line.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub enum Kind {
    /// Opening or closing fence marker.
    Fence,
    /// Pipe-leading table row.
    Table,
    /// Paragraph-interrupting block.
    Interrupt(Interrupt),
    /// Lazy text or other non-interrupting material.
    Paragraph,
    /// Unquoted ATX heading.
    Heading,
    /// Unquoted thematic break.
    Break,
}

/// Absolute coordinates survive classification relative to an enclosing item.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub struct Block {
    /// The original leading width, before any container is stripped.
    pub column: usize,
    /// The boundary rule to use.
    pub kind: Kind,
}

verified_kernel_function! {
/// Retain the source column when interpreting a relative classification.
/// For example, a quoted heading interrupts as a quote.
pub(super) fn block_event(class: LineClass, quoted: bool, interruption: Option<Interrupt>, column: usize) -> Block;
ensures(result =>
    result.column == column,
    result.kind == crate::block_spec::kind(class, quoted, interruption),
);
{
    let kind = if classified_block(class, quoted, column).is_some() {
        match class {
            LineClass::AtxHeading => Kind::Heading,
            _ => Kind::Break,
        }
    } else if let Some(reason) = interruption {
        Kind::Interrupt(reason)
    } else if is_table_class(class) {
        Kind::Table
    } else {
        Kind::Paragraph
    };
    Block { column, kind }
}
}

verified_loop_function! {
/// A lazy continuation prunes only deeper markers. For example, column zero
/// keeps a margin item even when its content starts at column three.
pub(super) fn prune_deeper(levels: &mut Vec<Level>, column: usize) -> usize;
ensures(result =>
    crate::block_spec::lazy_cut(old(levels)@, column, result as int),
    final(levels)@ == old(levels)@.take(result as int),
    crate::list_spec::inv(old(levels)@) ==> crate::list_spec::inv(final(levels)@),
);
before { let mut keep = levels.len(); }
while (keep > 0 && levels[keep - 1].depth > column) invariant(
    levels@ == old(levels)@,
    keep <= levels@.len(),
    forall|i: int| keep <= i < levels@.len() ==> levels@[i].depth > column,
) decreases(keep) {
    keep -= 1;
}
proof_after {
    crate::block_spec::lemma_lazy_paragraph_continues(levels@, column, keep as int);
}
after {
    levels.truncate(keep);
    keep
}
}

verified_kernel_function! {
/// Apply a non-item event. After a blank, even a paragraph at the margin
/// ends all lists. Without one it can continue a margin item.
pub(super) fn apply_block(levels: &mut Vec<Level>, block: Block, blank: bool) -> usize;
ensures(result =>
    crate::block_spec::spec_apply(old(levels)@, block, blank, result as int),
    final(levels)@ == old(levels)@.take(result as int),
    crate::list_spec::inv(old(levels)@) ==> crate::list_spec::inv(final(levels)@),
);
{
    if blank || !matches!(block.kind, Kind::Paragraph | Kind::Table) {
        end_lists_at(levels, block.column)
    } else {
        prune_deeper(levels, block.column)
    }
}
}
