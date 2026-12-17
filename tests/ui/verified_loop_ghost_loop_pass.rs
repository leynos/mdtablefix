//! Check Cargo expansion of the shared verification macros. Verus-only
//! snapshots must disappear while ordinary loop bodies remain type checked.

#[macro_use]
#[expect(
    unexpected_cfgs,
    reason = "trybuild does not inherit the workspace verus_keep_ghost registration"
)]
mod kernel_macros {
    //! Import the production macros so this fixture checks the same Cargo
    //! expansion as the canonical parser and renderer.

    include!("../../src/verified_kernel_macros.rs");
}

verified_loop_function! {
    fn with_snapshot(limit: usize) -> usize;
    ensures(out => out == limit);
    before { let mut n = 0; }
    while (n < limit) invariant(n <= limit) decreases(limit - n) { n += 1; }
    ghost_loop { let ghost previous = n; }
    proof_loop { assert(n == previous + 1); }
    after { n }
}

verified_loop_function! {
    fn without_snapshot(limit: usize) -> usize;
    ensures(out => out == limit);
    before { let mut n = 0; }
    while (n < limit) invariant(n <= limit) decreases(limit - n) { n += 1; }
    after { n }
}

verified_kernel_function! {
    fn both(limit: usize) -> (usize, usize);
    ensures(out => out == (limit, limit));
    { (with_snapshot(limit), without_snapshot(limit)) }
}

fn main() {
    let _: fn(usize) -> (usize, usize) = both;
}
