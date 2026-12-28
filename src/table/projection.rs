//! Project recovered table rows and recognize ASCII pipe-only candidates.
//!
//! [`data_rows`] removes a promoted separator only when its index is in range,
//! preserving every other row in order. [`pipe_only_ascii`] identifies lines
//! made only from ASCII whitespace and pipes that contain at least one pipe.
//! `src/table/mod.rs` uses these helpers from `parse_and_validate` and
//! `is_pipe_only`. `verus/lib.rs` includes this file as `production_projection`,
//! so the verified executable bodies are the production bodies. Under
//! `verus_keep_ghost`, the module also supplies the pipe predicate
//! specification and its witnesses. These claims cover the projection after
//! row recovery and the ASCII predicate. They do not prove row preservation
//! through recovery, Unicode fallback, native rendering, or pipeline
//! idempotence.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../verified_kernel_macros.rs");

verified_kernel_function! {
/// Move every recovered row except the promoted separator into the renderer.
///
/// For example, promoting row one of three retains rows zero and two.
pub(super) fn data_rows(mut rows: Vec<Vec<String>>, separator: Option<usize>) -> Vec<Vec<String>>;
ensures(out =>
    match separator {
        Some(i) if i < rows@.len() => {
            &&& out@.len() + 1 == rows@.len()
            &&& forall|j: int| 0 <= j < out@.len() ==>
                #[trigger] out@[j] == rows@[if j < i { j } else { j + 1 }]
        },
        _ => out@ == rows@,
    },
);
{
    match separator {
        Some(index) if index < rows.len() => {
            rows.remove(index);
        }
        _ => {}
    }
    rows
}
}

verified_loop_function! {
/// Decide whether an ASCII line consists of whitespace and at least one pipe.
///
/// For example, a single pipe after indentation is a reason to reject reflow.
pub(super) fn pipe_only_ascii(bytes: &[u8]) -> bool;
ensures(out =>
    out == pipe_only_ascii_spec(bytes@),
);
before {
    let mut index = 0;
    let mut pipe = false;
}
while (index < bytes.len()) invariant(
    index <= bytes@.len(),
    pipe == (exists|i: int| 0 <= i < index && bytes@[i] == 124),
    forall|i: int| 0 <= i < index ==>
        bytes@[i] == 124 || bytes@[i] == 32 || 9 <= bytes@[i] <= 13,
) decreases(bytes.len() - index) {
    match bytes[index] {
        b'|' => pipe = true,
        b' ' | 9..=13 => {},
        _ => return false,
    }
    index += 1;
}
after { pipe }
}

#[cfg(verus_keep_ghost)]
verus! {
pub open spec fn pipe_only_ascii_spec(bytes: Seq<u8>) -> bool {
    ((exists|i: int| 0 <= i < bytes.len() && bytes[i] == 124)
        && (forall|i: int| 0 <= i < bytes.len() ==>
            bytes[i] == 124 || bytes[i] == 32 || 9 <= bytes[i] <= 13))
}

/// Witness both pipe-only examples and the neighbouring content row.
pub proof fn lemma_pipe_guard_witnesses()
{
    assert(pipe_only_ascii_spec(seq![32u8, 124u8]));
    assert(pipe_only_ascii_spec(seq![124u8, 32u8, 32u8, 124u8, 32u8, 32u8, 124u8]));
    assert(!pipe_only_ascii_spec(seq![124u8, 32u8, 97u8, 32u8, 124u8]));
}
}
