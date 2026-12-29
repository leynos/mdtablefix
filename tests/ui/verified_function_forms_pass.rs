//! Compile all production function macro arms without executing their bodies.
#![expect(unexpected_cfgs, reason = "trybuild does not inherit Verus cfg registration")]
#[macro_use]
mod macros {
    //! Load the shared production macro, including its literal trust marker.
    include!("../../src/verified_function_macros.rs");
}
verified_kernel_function! {
    pub fn plain(n: usize) -> usize;
    ensures(out => out == n);
    { n }
}
verified_kernel_function! {
    #[cfg_attr(verus_keep_ghost, verifier::external_body)]
    pub fn external(n: usize) -> usize;
    ensures(out => out == n);
    { n }
}
verified_kernel_function! {
    pub fn split(n: usize) -> usize;
    ensures(out => out == n);
    before { let value = n; }
    proof_after { assert(value == n); }
    after { value }
}
fn main() {}
