//! Character-addressed string primitives for the canonical table kernel.
//!
//! The bodies in this module compile unchanged under Cargo and under Verus.
//! Under the verifier the string operations come from `vstd`'s
//! `StrSliceExecFns` and `StringExecFns`; Cargo builds get the same names with
//! the same meaning from the traits below. Sharing the bodies is what keeps the
//! executable model and the verified model one piece of code.
//!
//! Everything here speaks in character indices rather than byte offsets,
//! because the canonical model measures widths in characters and the verifier
//! reasons about sequences of characters. A caller must keep every index at or
//! below the string's character length.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use super::display_width;

/// Character-addressed access to a string slice.
///
/// `vstd` supplies these methods under the verifier. The method names are
/// deliberately identical so that the kernel bodies in this module need no
/// build-dependent spelling.
#[cfg(not(verus_keep_ghost))]
pub(crate) trait StrSliceExecFns {
    /// Number of characters, not bytes.
    fn unicode_len(&self) -> usize;

    /// The character at character index `i`.
    ///
    /// Callers pass `i < unicode_len()`. The fallback keeps an out-of-range
    /// index from panicking in ordinary builds, where the precondition is not
    /// checked.
    fn get_char(&self, i: usize) -> char;

    /// Characters in `from..to`, as a slice of the same string.
    fn substring_char(&self, from: usize, to: usize) -> &str;
}

#[cfg(not(verus_keep_ghost))]
impl StrSliceExecFns for str {
    fn unicode_len(&self) -> usize { self.chars().count() }

    fn get_char(&self, i: usize) -> char { self.chars().nth(i).unwrap_or('\0') }

    fn substring_char(&self, from: usize, to: usize) -> &str {
        let start = self
            .char_indices()
            .nth(from)
            .map_or(self.len(), |(byte, _)| byte);
        let end = self
            .char_indices()
            .nth(to)
            .map_or(self.len(), |(byte, _)| byte);
        &self[start..end]
    }
}

/// Construction and extension of an owned string.
///
/// As with [`StrSliceExecFns`], these names mirror `vstd`'s `StringExecFns`.
#[cfg(not(verus_keep_ghost))]
pub(crate) trait StringExecFns {
    /// Builds an owned string from a slice.
    fn from_str(s: &str) -> String;

    /// Appends `other` to the end of this string.
    fn append(&mut self, other: &str);
}

#[cfg(not(verus_keep_ghost))]
impl StringExecFns for String {
    fn from_str(s: &str) -> String { s.to_owned() }

    fn append(&mut self, other: &str) { self.push_str(other); }
}

/// Escapes every literal pipe so a renderer cannot read it as a separator.
///
/// The escape is exactly the one the reflow pipeline writes: a pipe becomes a
/// backslash followed by a pipe, and every other character is copied. Because
/// the inserted backslash is never itself escaped, reading the escaped text
/// back with [`crate::table::canonical_parse`]'s rule recovers the payload
/// exactly, including payloads that already contain backslashes.
#[must_use]
pub(crate) fn escape_payload(payload: &str) -> String {
    escape_from(payload, 0, String::from_str(""))
}

/// Escapes `payload` from character index `index`, appending to `out`.
fn escape_from(payload: &str, index: usize, out: String) -> String {
    if index >= payload.unicode_len() {
        out
    } else {
        let mut next = out;
        if payload.get_char(index) == '|' {
            next.append("\\|");
        } else {
            next.append(payload.substring_char(index, index + 1));
        }
        escape_from(payload, index + 1, next)
    }
}

/// Width of a payload as the renderer emits it, after pipe escaping.
#[must_use]
pub(crate) fn emitted_width(payload: &str) -> usize {
    display_width(escape_payload(payload).as_str())
}

/// Removes leading and trailing ASCII spaces from `text`.
///
/// Only spaces are trimmed. The renderer pads with spaces, so this is the
/// exact inverse of the padding it writes; a payload that itself begins or
/// ends with a space is outside the canonical model the round-trip theorem
/// covers, and [`super::canonical_repair`] trims it before making a table.
#[must_use]
pub(crate) fn trim_spaces(text: &str) -> String {
    let len = text.unicode_len();
    let start = skip_leading_spaces(text, 0, len);
    let end = skip_trailing_spaces(text, start, len);
    if start == end {
        String::from_str("")
    } else {
        String::from_str(text.substring_char(start, end))
    }
}

/// Index of the first non-space character at or after `index`.
pub(crate) fn skip_leading_spaces(text: &str, index: usize, end: usize) -> usize {
    if index < end && text.get_char(index) == ' ' {
        skip_leading_spaces(text, index + 1, end)
    } else {
        index
    }
}

/// Index just past the last non-space character before `end`.
pub(crate) fn skip_trailing_spaces(text: &str, start: usize, end: usize) -> usize {
    if end > start && text.get_char(end - 1) == ' ' {
        skip_trailing_spaces(text, start, end - 1)
    } else {
        end
    }
}

/// Removes line-break characters from `text`.
///
/// A canonical table is a sequence of lines, so a payload can never contain a
/// line break. Repair accepts arbitrary caller text, including a string that
/// still carries one, and this is where such a character is dropped rather
/// than being allowed to split a rendered row.
#[must_use]
pub(crate) fn remove_line_breaks(text: &str) -> String {
    filter_line_breaks(text, 0, String::from_str(""))
}

/// Copies `text` from `index`, dropping carriage returns and line feeds.
fn filter_line_breaks(text: &str, index: usize, out: String) -> String {
    if index >= text.unicode_len() {
        out
    } else {
        let character = text.get_char(index);
        let mut next = out;
        if character != '\n' && character != '\r' {
            next.append(text.substring_char(index, index + 1));
        }
        filter_line_breaks(text, index + 1, next)
    }
}

/// Appends `count` ASCII spaces to `out`.
pub(crate) fn push_spaces(count: usize, out: String) -> String {
    if count == 0 {
        out
    } else {
        let mut next = out;
        next.append(" ");
        push_spaces(count - 1, next)
    }
}

/// Appends `count` hyphens to `out`.
pub(crate) fn push_dashes(count: usize, out: String) -> String {
    if count == 0 {
        out
    } else {
        let mut next = out;
        next.append("-");
        push_dashes(count - 1, next)
    }
}
