//! Decimal marker scanning and rendering shared by the list pass and Verus.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../verified_kernel_macros.rs");

verified_loop_function! {
/// Scan a positive decimal marker, returning the offset after its dot.
/// For example, `08. text` returns three. All-zero markers return zero.
pub(super) fn marker_end(body: &[u8]) -> usize;
ensures(result =>
    result <= body.len(),
    forall|k: int| crate::marker_spec::marker(body@, k) <==> (k == result && result != 0),
);
before {
    let mut i = 0usize;
    let mut positive = false;
}
while (i < body.len() && (48..58).contains(&body[i])) invariant(
    i <= body@.len(),
    positive == crate::marker_spec::positive(body@, i as int),
    forall|j: int| 0 <= j < i ==> 48 <= #[trigger] body@[j] <= 57,
) decreases(body.len() - i) {
    positive = positive || body[i] != 48;
    i += 1;
}
proof_loop {
    if body@[i - 1] != 48 {
        assert(crate::marker_spec::positive(body@, i as int)) by {
            assert(0 <= i - 1 < i && body@[i - 1] != 48);
        }
    }
}
proof_after {
    crate::marker_spec::lemma_scan(body@, i as int);
}
after {
    if i == 0 || i == body.len() {
        0
    } else if body[i] == 46 && positive {
        i + 1
    } else {
        0
    }
}
}

verified_loop_function! {
/// Render a positive counter and its dot. For example, ten emits `10.`.
/// At most twenty decimal digits fit in a supported machine word.
pub(super) fn render_marker(number: usize) -> Vec<u8>;
requires(number > 0);
ensures(result => result@ == crate::marker_spec::decimal(number as nat) + seq![46u8]);
before {
    let mut remaining = number;
    let mut output = Vec::new();
    output.push(46u8);
}
while (remaining > 0) invariant(
    crate::marker_spec::decimal(remaining as nat) + output@ ==
        crate::marker_spec::decimal(number as nat) + seq![46u8],
) decreases(remaining) {
    let digit = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9][remaining % 10];
    output.insert(0, 48u8 + digit);
    remaining /= 10;
}
proof_loop { reveal_with_fuel(crate::marker_spec::decimal, 2); }
after { output }
}

verified_kernel_function! {
/// A returning marker first discards deeper counters. For example, a
/// depth-zero item following a nested item resumes the outer count.
pub(super) fn next_number(levels: &mut Vec<super::containment::Level>, depth: usize, sep: &[u8]) -> usize;
ensures(result =>
    result == crate::marker_spec::next(old(levels)@, depth),
    final(levels)@ == crate::marker_spec::item(old(levels)@, depth, sep@),
);
before {
    let _keep = super::containment::prune_deeper(levels, depth);
    let result = super::containment::number_item(levels, depth, sep);
}
proof_after { crate::marker_spec::lemma_cut(old(levels)@, depth, _keep as int); }
after { result }
}
