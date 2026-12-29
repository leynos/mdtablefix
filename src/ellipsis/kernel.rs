//! Emit the scalar output for one maximal unprotected ASCII dot run.
//!
//! Use this pure kernel after the Markdown scanner has identified a prose gap.
//! `replace_dot_runs` in `src/ellipsis/mod.rs` owns regex-based segmentation
//! and calls `emit_run` for each maximal run. This module does not parse
//! Markdown. The proof in `verus/lib.rs` establishes that `emit_run` returns
//! exactly the sequence specified by `ellipsis_spec::run`.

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
