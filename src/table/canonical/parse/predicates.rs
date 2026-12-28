//! Character predicates owned by canonical row scanning and border removal.
//!
//! The scanner and border remover share the rule that a backslash immediately
//! before a pipe escapes that pipe. These predicates keep the bounds guards
//! alongside the character tests, without storing state in payload strings.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verified_kernel_function! {
    /// Recognizes the two-character pipe escape at the current scanner index.
    ///
    /// The characters `['\\', '|']` at `0..2` form an escape. The bounds
    /// guard precedes inspection of the second character.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the precondition bounds the cursor and the guard bounds lookahead")]
    pub(super) fn is_pipe_escape(chars: &[char], index: usize, end: usize) -> bool;
    requires(
        index < end <= chars@.len(),
    );
    ensures(out =>
        out == (chars@[index as int] == '\\' && index + 1 < end && chars@[index as int + 1] == '|'),
    );
    {
        chars[index] == '\\' && index + 1 < end && chars[index + 1] == '|'
    }
}

verified_kernel_function! {
    /// Recognizes one optional unescaped closing border pipe.
    ///
    /// For `['|', 'a', '|']` with start one, the final pipe is structural.
    /// A backslash immediately before it makes it payload, including when
    /// that backslash follows another backslash.
    #[expect(clippy::indexing_slicing, reason = "Verus proves short-circuit guards establish one or two available characters")]
    pub(super) fn has_trailing_border(chars: &[char], start: usize) -> bool;
    requires(
        start <= chars@.len(),
    );
    ensures(out =>
        out == (start < chars@.len() && chars@[chars@.len() as int - 1] == '|' && (chars@.len() - 1
            <= start || chars@[chars@.len() as int - 2] != '\\')),
    );
    {
        start < chars.len()
            && chars[chars.len() - 1] == '|'
            && (chars.len() - 1 <= start || chars[chars.len() - 2] != '\\')
    }
}
