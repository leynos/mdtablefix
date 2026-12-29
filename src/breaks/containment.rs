//! Shared break decisions after list placement and quote recognition.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verified_kernel_function! {
/// A break at column three remains inside an item beginning at column three.
pub(crate) fn contains_block(content: usize, indent: usize) -> bool;
ensures(result => result == (indent >= content));
{ content <= indent }
}

verified_kernel_function! {
/// Retain a quote or item prefix, dropping only incidental root indentation.
/// For example, three spaces remain under a numbered item but disappear at root.
pub(crate) fn emitted_prefix(prefix: &str, depth: usize, content: usize) -> &str;
ensures(result =>
    result@ == crate::break_spec::prefix_after(prefix@, depth, content),
);
before {}
proof_after { reveal_strlit(""); }
after {
    if depth > 0 || content > 0 { prefix } else { "" }
}
}

verified_kernel_function! {
/// Return an owned prefixed line, or reuse the canonical line at root.
/// For example, an item at column three keeps its three leading spaces.
pub(crate) fn emitted_break(prefix: &str, depth: usize, content: usize, canonical: &str) -> Option<String>;
ensures(result =>
    (match result { Some(line) => line@, None => canonical@ })
        == crate::break_spec::prefix_after(prefix@, depth, content) + canonical@,
);
{
    let retained = emitted_prefix(prefix, depth, content);
    if retained.is_empty() {
        None
    } else {
        let mut line = String::new();
        line.push_str(retained);
        line.push_str(canonical);
        Some(line)
    }
}
}
