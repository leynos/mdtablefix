//! Emit one maximal unprotected dot run, independently of Markdown parsing.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../verified_kernel_macros.rs");

verified_kernel_function! {
/// Split the run into complete triples and remaining literal dots.
/// For example, five dots yield one ellipsis and two dots.
fn counts(len: usize) -> (usize, usize);
ensures(result => result.0 == len / 3, result.1 == len % 3);
{ (len / 3, len % 3) }
}

verified_loop_function! {
/// Render a maximal dot run. For example, four dots become `….`.
pub(crate) fn emit_run(len: usize) -> Vec<char>;
ensures(result => result@ == crate::ellipsis_spec::run(len as nat));
before {
    let (triples, remainder) = counts(len);
    let total = triples + remainder;
    let mut output = Vec::with_capacity(total);
}
while (output.len() < total) invariant(
    output@.len() <= total,
    total == len / 3 + len % 3,
    triples == len / 3,
    forall|i: int| 0 <= i < output@.len() ==> output@[i] == (if i < triples { '…' } else { '.' }),
) decreases(total - output@.len()) {
    let ch = if output.len() < triples { '…' } else { '.' };
    output.push(ch);
}
proof_after {
    assert(output@ =~= crate::ellipsis_spec::run(len as nat));
}
after { output }
}
