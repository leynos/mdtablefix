//! Pure character-sequence kernel for Markdown structural classification.
//!
//! This module intentionally accepts only character slices and explicit
//! context. It has no borrowed-string ranges, regular expressions, I/O, or
//! ambient state, so `verus/lib.rs` can compile this production body directly.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("verified_kernel_macros.rs");

#[path = "classify_kernel_consumers.rs"]
pub(crate) mod consumers;
#[path = "classify_kernel_predicates.rs"]
mod predicates;
#[path = "classify_kernel_setext.rs"]
pub(crate) mod setext;
use predicates::{
    body_starts_with_pipe,
    char_at,
    is_atx_heading,
    is_blank,
    is_blank_from,
    is_closing_fence,
    is_fence_marker,
    is_list_item,
    is_setext_underline,
    is_table_delimiter,
    is_thematic_break,
};

/// A Unicode scalar offset into the character sequence supplied to the kernel.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub(crate) struct CharIndex(pub(crate) usize);

/// The structural role of a line after its indentation and blockquote prefix.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub enum LineClass {
    /// Text that can form a paragraph and may be the candidate of a Setext pair.
    ParagraphText,
    /// An ATX heading with a hash run followed by whitespace or end of line.
    AtxHeading,
    /// A `===` or `---` underline whose preceding line is compatible prose.
    SetextUnderline,
    /// A table alignment row containing pipes, colons, dashes, and whitespace.
    TableDelimiter,
    /// A pipe-leading table row that is not an alignment row.
    TableRow,
    /// An opening or closing backtick/tilde fence marker.
    FenceMarker,
    /// A three-or-more marker thematic break.
    ThematicBreak,
    /// An unordered or ordered list item marker followed by whitespace.
    ListItem,
    /// A whitespace-only line.
    Blank,
    /// Source content that must remain literal, such as indented or fenced code.
    Literal,
}

/// Fence state needed to distinguish literal fenced contents from markers.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub struct OpenFence {
    /// Character repeated by the fence marker.
    pub marker: char,
    /// Number of marker characters in the opening fence.
    pub marker_len: usize,
}

impl OpenFence {
    /// Records the marker that opened the current fenced region.
    #[must_use]
    #[cfg(test)]
    pub(crate) const fn new(marker: char, marker_len: usize) -> Self { Self { marker, marker_len } }
}

/// Context that makes a line classification independent of its caller.
#[cfg_attr(not(verus_keep_ghost), derive(Clone, Debug, Default, Eq, PartialEq))]
pub struct ClassifyCtxKernel {
    /// Whether the line is within an already-open fenced region.
    pub is_in_fence: bool,
    /// Opening marker whose compatible closing marker may end that region.
    pub open_fence: Option<OpenFence>,
    /// Structural class of the immediately preceding source line.
    pub previous: Option<LineClass>,
    /// Whether the current and preceding lines have identical structural prefixes.
    pub prefix_agrees: bool,
}

impl ClassifyCtxKernel {
    /// Builds a context for a fenced region.
    #[must_use]
    #[cfg(test)]
    pub(crate) const fn in_fence(open_fence: OpenFence) -> Self {
        Self {
            is_in_fence: true,
            open_fence: Some(open_fence),
            previous: None,
            prefix_agrees: false,
        }
    }

    /// Builds context for the line that follows a classified source line.
    #[must_use]
    pub(crate) const fn following(previous: LineClass, prefix_agrees: bool) -> Self {
        Self {
            is_in_fence: false,
            open_fence: None,
            previous: Some(previous),
            prefix_agrees,
        }
    }
}

/// A structural result and the scalar offset of the scanner's body.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub(crate) struct KernelClassification {
    /// Structural class selected by [`classify_seq`].
    pub(crate) class: LineClass,
    /// First scalar after the indentation and blockquote prefix.
    ///
    /// This offset is never greater than the input character-sequence length.
    pub(crate) body_start: CharIndex,
}
verified_kernel_function! {
/// Classifies one character sequence using the shared structural precedence.
#[must_use]
pub(crate) fn classify_seq(chars: &[char], ctx: &ClassifyCtxKernel) -> KernelClassification;
ensures(result =>
    result.class == crate::spec_classify(chars@, ctx@),
    result.body_start.0 as int == crate::spec_line_parts(chars@).0,
    result.body_start.0 <= chars@.len(),
);
{
    let (body_start, is_literal) = line_parts(chars);
    if ctx.is_in_fence {
        if is_literal {
            return classified(LineClass::Literal, body_start);
        }
        return classify_within_fence(chars, body_start, ctx);
    }
    if is_blank(chars) || is_blank_from(chars, body_start) {
        return classified(LineClass::Blank, body_start);
    }
    if is_literal {
        return classified(LineClass::Literal, body_start);
    }
    classify_open_text(chars, body_start, ctx)
}
}
verified_kernel_function! {
/// Classifies a line inside an open fenced region.
fn classify_within_fence(
    chars: &[char],
    body_start: usize,
    ctx: &ClassifyCtxKernel,
) -> KernelClassification;
requires(body_start <= chars@.len());
ensures(result =>
    result.class == crate::spec_within_fence(chars@, body_start as int, ctx@),
    result.body_start.0 == body_start,
);
{
    match ctx.open_fence {
        Some(open) if is_closing_fence(chars, body_start, open) => {
            return classified(LineClass::FenceMarker, body_start);
        }
        Some(_) | None => {}
    }
    classified(LineClass::Literal, body_start)
}
}
verified_kernel_function! {
/// Whether the line continues a paragraph whose prefix it repeats, so its
/// underline may turn the pair into a Setext heading.
///
/// All three conditions are load-bearing. A Setext underline is only an
/// underline when a paragraph text line immediately precedes it, when the two
/// lines carry the same structural prefix, and when the underline itself is a
/// valid `===` or `---` run.
fn is_setext_follow_up(
    chars: &[char],
    body_start: usize,
    previous: Option<LineClass>,
    prefix_agrees: bool,
) -> bool;
requires(body_start <= chars@.len());
ensures(result => result == (
    matches!(previous, Some(LineClass::ParagraphText))
        && prefix_agrees
        && crate::spec_setext_underline(chars@, body_start as int)
));
{
    matches!(previous, Some(LineClass::ParagraphText))
        && prefix_agrees
        && is_setext_underline(chars, body_start)
}
}

verified_kernel_function! {
/// Applies structural precedence outside fenced regions.
fn classify_open_text(
    chars: &[char],
    body_start: usize,
    ctx: &ClassifyCtxKernel,
) -> KernelClassification;
requires(body_start <= chars@.len());
ensures(result =>
    result.class == crate::spec_open_text(chars@, body_start as int, ctx@),
    result.body_start.0 == body_start,
);
{
    if is_fence_marker(chars, body_start) {
        return classified(LineClass::FenceMarker, body_start);
    }
    if is_atx_heading(chars, body_start) {
        return classified(LineClass::AtxHeading, body_start);
    }
    if is_table_delimiter(chars, body_start) {
        return classified(LineClass::TableDelimiter, body_start);
    }
    if body_starts_with_pipe(chars, body_start) {
        return classified(LineClass::TableRow, body_start);
    }
    if is_setext_follow_up(chars, body_start, ctx.previous, ctx.prefix_agrees) {
        return classified(LineClass::SetextUnderline, body_start);
    }
    if is_thematic_break(chars, body_start) {
        return classified(LineClass::ThematicBreak, body_start);
    }
    if is_list_item(chars, body_start) {
        return classified(LineClass::ListItem, body_start);
    }
    classified(LineClass::ParagraphText, body_start)
}
}
verified_kernel_function! {
/// Constructs a result without allowing the scalar offset to become implicit.
fn classified(class: LineClass, body_start: usize) -> KernelClassification;
ensures(result => result.class == class, result.body_start.0 == body_start);
{
    KernelClassification {
        class,
        body_start: CharIndex(body_start),
    }
}
}
verified_kernel_function! {
/// Whether the scanner should consume another blockquote marker at `cursor`.
///
/// Two facts decide it together. The marker test asks whether a `>` follows the
/// indentation measured from `column`; the fuel bound stops a scan on input
/// crafted to look like an unterminated chain of blockquotes. Keeping them as
/// one decision lets the scan loop state its stopping rule as a single
/// condition.
fn continues_quote_prefix(chars: &[char], cursor: usize, column: usize, fuel: usize) -> bool;
requires(cursor <= chars@.len(), column < 4);
ensures(result => result == (
    fuel > 0 && crate::spec_has_quote_prefix(chars@, cursor as int, column as int)
));
{
    fuel > 0 && has_quote_prefix(chars, cursor, column)
}
}

verified_loop_function! {
/// Locates the structural body and determines whether it is indented code.
fn line_parts(chars: &[char]) -> (usize, bool);
ensures(result =>
    result.0 <= chars@.len(),
    result.0 as int == crate::spec_line_parts(chars@).0,
    result.1 == crate::spec_line_parts(chars@).1,
);
before {
    let (outer_width, mut cursor) = indentation_at(chars, 0, 0);
    if outer_width >= 4 {
        return (0, true);
    }

    let mut column = outer_width;
    let mut fuel = chars.len() - cursor;
}
while (cursor < chars.len() && continues_quote_prefix(chars, cursor, column, fuel)) invariant(
    cursor <= chars@.len(),
    column < 4,
    fuel >= chars@.len() - cursor,
    crate::spec_line_parts_from(chars@, cursor as int, column as int, fuel as nat)
        == crate::spec_line_parts(chars@),
) decreases(fuel) {
        let (indent_width, after_indent) = indentation_at(chars, cursor, column);
        cursor = after_indent + 1;
        column = tab_offset(column + indent_width + 1);
        if cursor < chars.len() && matches!(char_at(chars, cursor), Some(' ')) {
            cursor += 1;
            column = tab_offset(column + 1);
        }
        fuel -= 1;
}
proof_after {
    assert(cursor == chars@.len() || fuel > 0);
    let expected = (cursor as int,
        crate::spec_indentation_at(chars@, cursor as int, column as int, 0).0 >= 4);
    assert(crate::spec_line_parts_from(chars@, cursor as int, column as int, fuel as nat)
        == expected);
}
after {
    if cursor == chars.len() {
        return (cursor, false);
    }
    let (content_indent, _) = indentation_at(chars, cursor, column);
    (cursor, content_indent >= 4)
}
}
verified_kernel_function! {
/// Checks a blockquote marker without consuming the cursor.
fn has_quote_prefix(chars: &[char], cursor: usize, column: usize) -> bool;
requires(cursor <= chars@.len(), column < 4);
ensures(result => result == crate::spec_has_quote_prefix(chars@, cursor as int, column as int));
{
    let (indent_width, after_indent) = indentation_at(chars, cursor, column);
    indent_width < 4 && after_indent < chars.len() && matches!(char_at(chars, after_indent), Some('>'))
}
}
verified_kernel_function! {
/// Whether the indent scan should consume the scalar at `cursor`.
///
/// The scan stops at the end of input, once four columns have been measured —
/// the width that makes a line indented code — or at the first scalar that is
/// neither a space nor a tab. Stating all three as one rule keeps the loop
/// condition a single decision.
fn within_indent_run(chars: &[char], cursor: usize, width: usize) -> bool;
requires(cursor <= chars@.len());
ensures(result => result == (
    cursor < chars@.len()
        && width < 4
        && crate::spec_is_markdown_whitespace(chars@[cursor as int])
));
{
    cursor < chars.len() && width < 4 && matches!(char_at(chars, cursor), Some(' ' | '\t'))
}
}

verified_loop_function! {
/// Measures indentation columns and the following scalar offset from `start`.
fn indentation_at(chars: &[char], start: usize, column: usize) -> (usize, usize);
requires(start <= chars@.len(), column < 4);
ensures(result =>
    result.0 <= 4,
    start <= result.1 <= chars@.len(),
    result.0 as int == crate::spec_indentation_at(chars@, start as int, column as int, 0).0,
    result.1 as int == crate::spec_indentation_at(chars@, start as int, column as int, 0).1,
);
before {
    let mut width = 0;
    let mut cursor = start;
}
while (cursor < chars.len() && within_indent_run(chars, cursor, width)) invariant(
    start <= cursor <= chars@.len(),
    column < 4,
    width <= 7,
    crate::spec_indentation_at(chars@, cursor as int, column as int, width as int)
        == crate::spec_indentation_at(chars@, start as int, column as int, 0),
) decreases(chars@.len() - cursor) {
        if matches!(char_at(chars, cursor), Some(' ')) {
            width += 1;
        } else {
            width += 4 - tab_offset(column + width);
        }
        cursor += 1;
}
after {
    (if width >= 4 { 4 } else { width }, cursor)
}
}

verified_kernel_function! {
/// Reduces the bounded indentation cursor to its position in a tab stop.
/// The cursor sums a column below four and an indentation width at most seven.
fn tab_offset(column: usize) -> usize;
requires(column <= 10);
ensures(result => result as int == column as int % 4);
{
    if column >= 8 { column - 8 } else if column >= 4 { column - 4 } else { column }
}
}
