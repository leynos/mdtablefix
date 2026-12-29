//! Reject trust markers other than the literal supported external-body marker.
include!("../../src/verified_function_macros.rs");
verified_kernel_function! {
    #[cfg_attr(verus_keep_ghost, verifier::unsupported_marker)]
    pub fn invalid(n: usize) -> usize;
    ensures(out => out == n);
    { n }
}
fn main() {}
