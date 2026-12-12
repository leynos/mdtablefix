//! Canonical Markdown table model with a render/parse round trip.
//!
//! The reflow pipeline normalizes tables in place, so its output is a fixed
//! point only relative to the pipeline's own notion of a table. This module
//! states that notion directly. A [`Table`] is rectangular, has at least one
//! column, carries one [`Align`] per column, and its payloads contain no
//! leading or trailing spaces and no line breaks. For every such table `t`,
//! [`canonical_parse`] of [`canonical_render`]`(t)` returns `t`. That is the
//! theorem issue #487 asks for, and `verus/lib.rs` proves it about the bodies
//! in this module rather than about a model free to drift from them.
//!
//! Three properties are stated separately because they can fail separately:
//!
//! - **Escaping.** A payload pipe is written `\|` and read back as a literal pipe, so it never
//!   opens a column.
//! - **Width.** A column is as wide as the widest *emitted* payload, measured after escaping, with
//!   three columns as the Markdown minimum. Byte length and unescaped width are both wrong
//!   measures; the CJK and `\|` fixtures exist to catch either substitution.
//! - **Padding.** Padding is spaces after the payload. Parsing trims it, so it is layout and never
//!   content, and it cannot change the next column's width.
//!
//! The model is deliberately smaller than production reflow: it has no
//! indentation, no continuation rows, and no repair of malformed source.
//! [`canonical_repair`] bridges arbitrary lines to the model, but it is outside
//! the theorem and guarantees only that its result is well formed.
//!
//! Display width is the one external contract. The proof reasons about it only
//! through the properties `docs/verification.md` records: it is non-negative,
//! zero for the empty string, additive over concatenation, and one for an
//! ASCII space. The Unicode tables themselves are trusted, as Unicode width
//! always must be.
//!
//! The theorem's next step is compositional: this result is about one table,
//! and applying the reflow pipeline's other passes in a different order is
//! issue #484's subject, not this module's.

#[cfg(not(verus_keep_ghost))]
use unicode_width::UnicodeWidthStr;

mod parse;
mod render;
mod repair;
mod text;

#[cfg(test)]
mod tests;

pub use parse::canonical_parse;
pub use render::canonical_render;
pub use repair::canonical_repair;

/// How a column's cells are aligned in the delimiter row.
///
/// The variants map onto the colon spellings the Markdown grammar gives the
/// delimiter cells; [`canonical_render`] writes them and [`canonical_parse`]
/// reads them back.
#[derive(Clone, Copy)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub enum Align {
    /// No colons: the source left the alignment unspecified.
    None,
    /// A leading colon: text is left-aligned.
    Left,
    /// A trailing colon: text is right-aligned.
    Right,
    /// Both colons: text is centred.
    Center,
}

/// A canonical Markdown table.
///
/// `rows` is rectangular and non-empty, `align` has one entry per column, and
/// every payload is free of leading or trailing ASCII spaces and of line
/// breaks. [`canonical_repair`] always produces a table of this shape; a table
/// built by hand must uphold it, because [`canonical_render`] indexes rows by
/// column.
#[derive(Clone)]
#[cfg_attr(not(verus_keep_ghost), derive(Debug, Eq, PartialEq))]
pub struct Table {
    /// Content rows in document order, including the header at index zero.
    pub rows: Vec<Vec<String>>,
    /// One alignment per column, in column order.
    pub align: Vec<Align>,
}

/// Display width of `text` in terminal columns.
///
/// Width is measured with `unicode-width`, so a wide CJK character counts as
/// two columns and a combining mark as none. It is not byte length and not
/// character count; the canonical renderer pads by this measure so a table's
/// columns line up in a terminal.
///
/// # Examples
///
/// ```
/// use mdtablefix::table::canonical::display_width;
///
/// assert_eq!(display_width("abc"), 3);
/// assert_eq!(display_width("漢"), 2);
/// assert_eq!(display_width(""), 0);
/// ```
#[cfg(not(verus_keep_ghost))]
#[must_use]
pub fn display_width(text: &str) -> usize { UnicodeWidthStr::width(text) }
