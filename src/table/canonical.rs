//! Canonical Markdown table model with a render/parse round trip.
//!
//! The reflow pipeline normalizes tables in place, so its output is a fixed
//! point only relative to the pipeline's own notion of a table. This module
//! states that notion directly. A [`Table`] is rectangular, has at least one
//! row and column, carries one [`Align`] per column, and its payloads contain no
//! leading or trailing ASCII spaces and no carriage return or line feed.
//! For every such table `t`,
//! [`canonical_parse`] of [`canonical_render`]`(t)` returns `t`. That is the
//! local property targeted by issue #487. The Verus entry point includes these
//! executable bodies and proves their refinement and round-trip composition.
//!
//! Every other Rust character is permitted, including U+001D and U+001F.
//! No payload character is reserved as parser state.
//!
//! Three properties are stated separately because they can fail separately:
//!
//! - **Escaping.** A payload pipe is written `\|` and read back as a literal pipe, so it never
//!   opens a column.
//! - **Width.** Each column takes the maximum escaped display width, with a minimum of three
//!   positions including alignment colons. The CJK and escaped-pipe fixtures catch byte counting
//!   and measuring before escaping.
//! - **Padding.** Padding is spaces after the payload. Parsing trims it, so it is layout and never
//!   content, and it cannot change the next column's width.
//!
//! The model is deliberately smaller than production reflow: it has no
//! indentation, no continuation rows, and no repair of malformed source.
//! [`canonical_repair`] bridges arbitrary lines to the model, but it is outside
//! the theorem and guarantees only that its result is well formed.
//!
//! Display width is a deterministic measurement of the entire escaped string.
//! Empty text occupies zero columns. Unicode ligatures can span concatenation
//! boundaries, so measuring fragments independently would change the result.
//! Replacing this measurement with byte length makes the `漢漢` regression
//! emit six dashes instead of four. To test the proof separately, in a copy
//! of `model::widest` replace `let w = width(escape(rows[0][col]));` with
//!
//! ```text
//! let s = escape(rows[0][col]);
//! let w = if s == seq!['漢', '漢'] { 6nat } else { width(s) };
//! ```
//!
//! Verus rejected the upper bound and the witness step of the attainment
//! argument in `lemma_width_maximum`, along with the executable loop
//! invariant (353 verified, two errors at revision `9ee163c`). Changing
//! only the trusted width adapter body would leave the proof unchanged.
//!
//! The theorem's next step is compositional: this result is about one table,
//! and applying the reflow pipeline's other passes in a different order is
//! issue #484's subject, not this module's.

#[cfg(not(verus_keep_ghost))]
use unicode_width::UnicodeWidthStr;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../verified_kernel_macros.rs");

/// Erases local proof annotations from ordinary executable builds.
#[cfg(not(verus_keep_ghost))]
macro_rules! canonical_proof {
    ($($tokens:tt)*) => {};
}
/// Expands local proof annotations through the pinned verifier.
#[cfg(verus_keep_ghost)]
macro_rules! canonical_proof { ($($tokens:tt)*) => { vstd::prelude::proof! { $($tokens)* } }; }

#[path = "canonical/parse.rs"]
mod parse;
#[path = "canonical/render.rs"]
mod render;
#[path = "canonical/repair.rs"]
mod repair;
#[cfg(test)]
#[path = "canonical/tests.rs"]
mod tests;
#[path = "canonical/text.rs"]
mod text;
pub use parse::canonical_parse;
pub use render::canonical_render;
pub use repair::canonical_repair;

#[cfg(verus_keep_ghost)]
#[path = "canonical/delimiter_lemmas.rs"]
pub mod delimiter_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/escape_lemmas.rs"]
pub mod escape_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/model.rs"]
pub mod model;
#[cfg(verus_keep_ghost)]
#[path = "canonical/normalize_lemmas.rs"]
pub mod normalize_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/render_lines_lemmas.rs"]
pub mod render_lines_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/row_borders.rs"]
pub mod row_borders;
#[cfg(verus_keep_ghost)]
#[path = "canonical/row_lemmas.rs"]
pub mod row_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/separator_lemmas.rs"]
pub mod separator_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/text_spec.rs"]
pub mod text_spec;
#[cfg(verus_keep_ghost)]
#[path = "canonical/theorem.rs"]
pub mod theorem;
#[cfg(verus_keep_ghost)]
#[path = "canonical/trim_lemmas.rs"]
pub mod trim_lemmas;
#[cfg(verus_keep_ghost)]
#[path = "canonical/width_lemmas.rs"]
pub mod width_lemmas;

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
#[cfg_attr(not(verus_keep_ghost), derive(Clone, Debug, Eq, PartialEq))]
pub struct Table {
    /// Content rows in document order, including the header at index zero.
    pub rows: Vec<Vec<String>>,
    /// One alignment per column, in column order.
    pub align: Vec<Align>,
}

verified_kernel_function! {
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
    /// assert_eq!(
    ///     display_width("abc"),
    ///     3,
    ///     "ASCII letters must occupy one column each"
    /// );
    /// assert_eq!(
    ///     display_width("漢"),
    ///     2,
    ///     "the CJK witness must occupy two columns"
    /// );
    /// assert_eq!(display_width(""), 0, "empty text must have zero width");
    /// ```
    #[cfg_attr(verus_keep_ghost, verifier::external_body)]
    pub fn display_width(text: &str) -> usize;
    ensures(out =>
        out as nat == model::width(text@),
        text@.len() == 0 ==> out == 0,
    );
    {
        #[cfg(not(verus_keep_ghost))]
        { UnicodeWidthStr::width(text) }
        #[cfg(verus_keep_ghost)]
        { unimplemented!() }
    }
}
