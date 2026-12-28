//! Production consumer decisions derived from the verified classifier.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use super::{ClassifyCtxKernel, LineClass, classify_seq};

verified_kernel_function! {
/// Selects the structural classes that terminate wrapping paragraphs.
///
/// For example, `wrapping_boundary_seq(&['*', '*', '*'],
/// &ClassifyCtxKernel::default())` returns `Some(LineClass::ThematicBreak)`.
#[must_use]
pub(crate) fn wrapping_boundary_seq(
    chars: &[char],
    ctx: &ClassifyCtxKernel,
) -> Option<LineClass>;
ensures(result => result == match crate::spec_classify(chars@, ctx@) {
    LineClass::AtxHeading => Some(LineClass::AtxHeading),
    LineClass::ThematicBreak => Some(LineClass::ThematicBreak),
    LineClass::ListItem => Some(LineClass::ListItem),
    _ => None,
});
{
    match classify_seq(chars, ctx).class {
        LineClass::AtxHeading => Some(LineClass::AtxHeading),
        LineClass::ThematicBreak => Some(LineClass::ThematicBreak),
        LineClass::ListItem => Some(LineClass::ListItem),
        _ => None,
    }
}
}

verified_kernel_function! {
/// Reports whether table buffering may treat a line as structural table input.
///
/// For example, `is_table_class(LineClass::TableDelimiter)` returns `true`.
#[must_use]
pub(crate) fn is_table_class(class: LineClass) -> bool;
ensures(result => result == (
    class == LineClass::TableDelimiter || class == LineClass::TableRow
));
{
    matches!(class, LineClass::TableDelimiter | LineClass::TableRow)
}
}

verified_kernel_function! {
/// Refuses thematic breaks before orphan-specifier syntax is considered.
///
/// For example, `can_be_orphan_specifier_seq(&['*', '*', '*'],
/// &ClassifyCtxKernel::default())` returns `false`.
#[must_use]
pub(crate) fn can_be_orphan_specifier_seq(
    chars: &[char],
    ctx: &ClassifyCtxKernel,
) -> bool;
ensures(result => result == (
    crate::spec_classify(chars@, ctx@) != LineClass::ThematicBreak
));
{
    !matches!(classify_seq(chars, ctx).class, LineClass::ThematicBreak)
}
}

verified_kernel_function! {
/// Accepts a Setext pair only when both structural roles match.
///
/// For example, `is_setext_pair_seq(&['T', 'i', 't', 'l', 'e'],
/// &ClassifyCtxKernel::default(), &['-', '-', '-'],
/// &ClassifyCtxKernel::following(LineClass::ParagraphText, true))` returns
/// `true`.
#[must_use]
pub(crate) fn is_setext_pair_seq(
    candidate: &[char],
    candidate_ctx: &ClassifyCtxKernel,
    underline: &[char],
    underline_ctx: &ClassifyCtxKernel,
) -> bool;
ensures(result => result == (
    crate::spec_classify(candidate@, candidate_ctx@) == LineClass::ParagraphText
        && crate::spec_classify(underline@, underline_ctx@) == LineClass::SetextUnderline
));
{
    is_setext_text_seq(candidate, candidate_ctx)
        && is_setext_underline_seq(underline, underline_ctx)
}
}

verified_kernel_function! {
/// Accepts Setext text only when the shared classifier sees paragraph text.
///
/// For example, `is_setext_text_seq(&['T', 'i', 't', 'l', 'e'],
/// &ClassifyCtxKernel::default())` returns `true`.
#[must_use]
pub(crate) fn is_setext_text_seq(chars: &[char], ctx: &ClassifyCtxKernel) -> bool;
ensures(result => result == (crate::spec_classify(chars@, ctx@) == LineClass::ParagraphText));
{
    matches!(classify_seq(chars, ctx).class, LineClass::ParagraphText)
}
}

verified_kernel_function! {
/// Accepts a Setext underline only under its preceding-paragraph context.
///
/// For example, `is_setext_underline_seq(&['-', '-', '-'],
/// &ClassifyCtxKernel::following(LineClass::ParagraphText, true))` returns
/// `true`.
#[must_use]
pub(crate) fn is_setext_underline_seq(chars: &[char], ctx: &ClassifyCtxKernel) -> bool;
ensures(result => result == (crate::spec_classify(chars@, ctx@) == LineClass::SetextUnderline));
{
    matches!(classify_seq(chars, ctx).class, LineClass::SetextUnderline)
}
}

verified_kernel_function! {
/// Selects only structural thematic breaks for canonicalization.
///
/// For example, `is_canonical_break_seq(&['*', '*', '*'],
/// &ClassifyCtxKernel::default())` returns `true`.
#[must_use]
pub(crate) fn is_canonical_break_seq(chars: &[char], ctx: &ClassifyCtxKernel) -> bool;
ensures(result =>
    result == (crate::spec_classify(chars@, ctx@) == LineClass::ThematicBreak),
    crate::spec_classify(chars@, ctx@) == LineClass::SetextUnderline ==> !result,
);
{
    matches!(classify_seq(chars, ctx).class, LineClass::ThematicBreak)
}
}

verified_kernel_function! {
/// Confirms that emitted Setext replacement is structurally an ATX heading.
///
/// For example, `is_atx_heading_seq(&['#', ' ', 'T'],
/// &ClassifyCtxKernel::default())` returns `true`.
#[must_use]
pub(crate) fn is_atx_heading_seq(chars: &[char], ctx: &ClassifyCtxKernel) -> bool;
ensures(result => result == (crate::spec_classify(chars@, ctx@) == LineClass::AtxHeading));
{
    matches!(classify_seq(chars, ctx).class, LineClass::AtxHeading)
}
}

verified_loop_function! {
/// Builds the exact seventy-underscore sequence emitted for thematic breaks.
///
/// For example, `canonical_break_chars()` returns seventy underscore
/// characters.
#[must_use]
pub(crate) fn canonical_break_chars() -> Vec<char>;
ensures(result =>
    result@.len() == 70,
    forall|i: int| 0 <= i < result@.len() ==> result@[i] == '_',
);
before {
    let mut result = Vec::new();
    let mut index = 0;
}
while (index < 70) invariant(
    index <= 70,
    result@.len() == index,
    forall|i: int| 0 <= i < result@.len() ==> result@[i] == '_',
) decreases(70 - index) {
    result.push('_');
    index += 1;
}
after { result }
}

verified_loop_function! {
/// Marks both source positions of every admitted Setext pair.
///
/// For example, text starts `[true, false, false]` protect `[true, true, false]`.
/// The detector consumes the underline with its text, so adjacent pairs
/// contribute four protected lines and an orphaned underline contributes none.
pub(crate) fn setext_verbatim_mask(starts: &[bool]) -> Vec<bool>;
ensures(result =>
    result@.len() == starts@.len(),
    forall|i: int| 0 <= i < starts@.len() ==>
        result@[i] == (starts@[i] || (i > 0 && starts@[i - 1])),
    forall|i: int| 0 <= i && i + 1 < starts@.len() && starts@[i] ==>
        result@[i] && result@[i + 1],
);
before {
    let mut result = Vec::new();
    let mut index = 0usize;
}
while (index < starts.len()) invariant(
    index <= starts@.len(),
    result@.len() == index,
    forall|i: int| 0 <= i < index ==>
        result@[i] == (starts@[i] || (i > 0 && starts@[i - 1])),
) decreases(starts@.len() - index) {
    let protect = starts[index] || (index > 0 && starts[index - 1]);
    result.push(protect);
    index += 1;
}
after { result }
}

verified_kernel_function! {
/// Rejects a proposed continuation if any preceding line could make it an underline.
///
/// For example, `['=', '=', '=']` is refused even before prefixes are attached.
pub(crate) fn safe_setext_continuation(chars: &[char]) -> bool;
ensures(result =>
    result ==> forall|ctx: crate::ClassifyCtxView|
        #[trigger] crate::spec_classify(chars@, ctx) != LineClass::SetextUnderline,
);
{
    let context = ClassifyCtxKernel {
        is_in_fence: false,
        open_fence: None,
        previous: Some(LineClass::ParagraphText),
        prefix_agrees: true,
    };
    !is_setext_underline_seq(chars, &context)
}
}
