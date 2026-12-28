//! Byte-level scanning helpers used by the tokenizer.
//!
//! Keeping these routines in their own module prevents the main tokenizer
//! module from growing too large while giving the low-level helpers a
//! dedicated place for documentation and unit tests.

use super::{
    backticks::{BacktickSearch, candidates, runs, select_close},
    inline_kernel::tick_end,
};

/// Advance `idx` while the predicate evaluates to `true`.
///
/// Returns the byte index of the first character for which `cond` fails.
/// This small helper keeps the scanning loops concise and avoids
/// materialising the source as a char buffer.
///
/// # Examples
///
/// ```rust,ignore
/// let text = "abc123";
/// let end = scan_while(text, 0, char::is_alphabetic);
/// assert_eq!(end, 3);
/// ```
pub(super) fn scan_while<F>(text: &str, start: usize, mut cond: F) -> usize
where
    F: FnMut(char) -> bool,
{
    let mut idx = start;
    for ch in text.get(start..).unwrap_or_default().chars() {
        if !cond(ch) {
            break;
        }
        idx += ch.len_utf8();
    }
    idx
}

/// Advance past an inflectional suffix glued to a closing inline-code fence.
///
/// Recognises alphabetic affixes (`s`, `ed`, `ing`), possessives (`'s`), and
/// hyphenated compounds (`-style`). Returns `start` when no suffix is present.
///
/// # Examples
///
/// ```rust,ignore
/// let text = "`VarGuard`s alive";
/// let close = 0 + "`VarGuard`".len();
/// assert_eq!(scan_code_suffix_end(text, close), close + 1);
/// ```
pub(super) fn scan_code_suffix_end(text: &str, start: usize) -> usize {
    let Some(rest) = text.get(start..) else {
        return start;
    };
    if rest.starts_with('-') {
        let first = rest.chars().nth(1);
        if first.is_some_and(char::is_alphabetic) {
            let after_hyphen = scan_while(text, start + 1, |ch| ch.is_alphabetic() || ch == '-');
            if after_hyphen > start + 1 {
                return after_hyphen;
            }
        }
    }

    if rest.starts_with('\'') {
        let after_apostrophe = scan_while(text, start + 1, char::is_alphabetic);
        if after_apostrophe > start + 1 {
            return after_apostrophe;
        }
    }

    scan_while(text, start, char::is_alphabetic)
}

/// Collect a range of characters into a [`String`].
///
/// # Examples
///
/// ```rust,ignore
/// let text = "abc";
/// assert_eq!(collect_range(text, 0, 2), "ab");
/// ```
pub(super) fn collect_range(text: &str, start: usize, end: usize) -> String {
    text.get(start..end).unwrap_or_default().to_owned()
}

/// Byte value used when checking whether Markdown punctuation is escaped.
pub(super) const BACKSLASH_BYTE: u8 = b'\\';
/// Returns the fence length when `text` begins with a backtick run.
pub(crate) fn opening_fence_run_len(bytes: &[u8], text: &str) -> Option<usize> {
    if text.is_empty() {
        return None;
    }

    let ch = text.chars().next()?;
    if ch != '`' || has_odd_backslash_escape_bytes(bytes, 0) {
        return None;
    }

    Some(tick_end(text.as_bytes(), 0))
}

/// Find an unmatched inline-code opener and return its fence length and tail.
///
/// Skip complete spans and reuse any lookahead beyond an escaped closer.
pub(crate) fn parse_open_code_span(text: &str) -> Option<(usize, &str)> {
    let mut search = BacktickSearch::default();
    for (opener, end) in candidates(text, |after, width| search.close(text, after, width)) {
        if end.is_none() {
            return Some((opener.len(), text.get(opener.end..)?));
        }
    }
    None
}

/// Check if a byte at the given index is preceded by an odd number of
/// backslashes.
///
/// An odd number of preceding backslashes means the byte is escaped.
pub(crate) fn has_odd_backslash_escape_bytes(bytes: &[u8], mut idx: usize) -> bool {
    let mut count = 0;
    while idx > 0 {
        idx -= 1;
        if bytes.get(idx) == Some(&BACKSLASH_BYTE) {
            count += 1;
        } else {
            break;
        }
    }
    count % 2 == 1
}

/// Check whether a `[` at `idx` follows an escaped `!` (i.e. "\\![").
///
/// Returns `false` when `idx == 0` because there is no preceding character, so
/// the bracket cannot follow an escaped bang at the very beginning of the
/// string. Otherwise verifies the previous byte is `b'!'` and delegates to
/// [`has_odd_backslash_escape_bytes`] to confirm the bang was escaped by an odd
/// number of backslashes.
pub(super) fn bracket_follows_escaped_bang(bytes: &[u8], idx: usize) -> bool {
    if idx == 0 || bytes.get(idx - 1) != Some(&b'!') {
        return false;
    }
    has_odd_backslash_escape_bytes(bytes, idx - 1)
}

#[cfg(test)]
pub(crate) fn has_unclosed_code_span(text: &str) -> bool { parse_open_code_span(text).is_some() }

/// Returns the byte position just past the first matching closing fence run.
///
/// Walks `text` looking for an unescaped backtick run of exactly
/// `fence_len` characters. When one is found, returns the byte index of the
/// character following the closing run. Returns `None` when no matching run
/// exists, or when `fence_len` is zero (since a zero-length fence cannot
/// match any real backtick run).
///
/// This helper is used by `split_reopen_span` so it can skip past the close
/// of a pre-existing span before searching the remainder for a new opener.
pub(crate) fn position_after_close(
    text: &str,
    search_start: usize,
    fence_len: usize,
) -> Option<usize> {
    if fence_len == 0 {
        return None;
    }

    select_close(runs(text, search_start).filter(|run| run.width() == fence_len))
}

/// A held span accepts an exact run even after a literal backslash. Outside
/// the span an escape consumes the first tick before a new opener can begin.
pub(crate) fn scan_continuation_span_state(continuation: &str, fence_len: usize) -> Option<usize> {
    let mut active = Some(fence_len);
    for run in runs(continuation, 0) {
        active = match active {
            Some(width) if width == run.width() => None,
            Some(width) => Some(width),
            None => run.opener().map(|start| run.end - start),
        };
    }
    active
}

/// Returns whether `continuation` begins with a closing fence for the open span
/// in `existing`.
#[cfg(test)]
#[must_use]
pub(crate) fn continuation_begins_with_closing_fence(existing: &str, continuation: &str) -> bool {
    let Some((open_fence_len, _content)) = parse_open_code_span(existing) else {
        return false;
    };

    let Some(run_len) = opening_fence_run_len(continuation.as_bytes(), continuation) else {
        return false;
    };

    open_fence_len == run_len
}
#[cfg(test)]
#[path = "scanning_tests.rs"]
mod tests;
