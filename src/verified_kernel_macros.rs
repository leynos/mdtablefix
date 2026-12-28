// Shared Cargo and Verus expansion forms for a production proof kernel.
//
// A kernel includes this file to emit one executable body for both builds:
// the plain Rust function Cargo compiles, and the same function carrying its
// contracts and loop invariants under Verus. Every kernel in this crate uses
// the same expansion, so a contract written here is the contract the verifier
// sees.
//
// Each macro matches the verifier's external-body marker as a literal, in its
// own arm, rather than through a `verifier::$external:ident` metavariable. A
// caller that names any other marker matches no arm, so the only trusted
// boundary a kernel can declare is the one the verification ledger records.

// Only verified bodies can carry a bounds expectation. Cargo checks that
// the named lint fires, while Verus checks the actual access is in bounds.
/// Emits the ordinary Rust form of a kernel function for Cargo builds.
#[cfg(not(verus_keep_ghost))]
macro_rules! verified_kernel_function {
    (
        $(#[doc = $doc:expr])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds:literal)])?
        $(#[must_use])?
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        before { $($before:tt)* }
        proof_after { $($proof_after:tt)* }
        after { $($after:tt)* }
    ) => {
        $(#[doc = $doc])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds)])?
        #[must_use]
        $visibility fn $name($($arguments)*) -> $result {
            $($before)*
            $($after)*
        }
    };
    (
        $(#[doc = $doc:expr])*
        $(#[must_use])?
        #[cfg_attr(verus_keep_ghost, verifier::external_body)]
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        $body:block
    ) => {
        $(#[doc = $doc])*
        #[must_use]
        #[cfg_attr(verus_keep_ghost, verifier::external_body)]
        $visibility fn $name($($arguments)*) -> $result $body
    };
    (
        $(#[doc = $doc:expr])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds:literal)])?
        $(#[must_use])?
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        $body:block
    ) => {
        $(#[doc = $doc])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds)])?
        #[must_use]
        $visibility fn $name($($arguments)*) -> $result $body
    };
}

/// Emits a scanner loop from one body while omitting proof annotations in Cargo.
///
/// An optional `ghost_loop` block captures proof values before each iteration.
/// Its statements are emitted before the shared executable body under Verus.
/// Ordinary Cargo builds erase that block together with the other proof regions.
#[cfg(not(verus_keep_ghost))]
macro_rules! verified_loop_function {
    (
        $(#[doc = $doc:expr])*
        $(#[must_use])?
        #[cfg_attr(verus_keep_ghost, verifier::external_body)]
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        before { $($before:tt)* }
        $(ghost_before { $($ghost_before:tt)* })?
        while ($condition:expr) invariant($($invariant:tt)*) $(decreases($($decreases:tt)*))? { $($loop_body:tt)* }
        $(ghost_loop { $($ghost_loop:tt)* })?
        $(proof_loop { $($proof_loop:tt)* })?
        $(proof_after { $($proof_after:tt)* })?
        after { $($after:tt)* }
    ) => {
        $(#[doc = $doc])*
        #[must_use]
        #[cfg_attr(verus_keep_ghost, verifier::external_body)]
        $visibility fn $name($($arguments)*) -> $result {
            $($before)*
            while $condition { $($loop_body)* }
            $($after)*
        }
    };
    (
        $(#[doc = $doc:expr])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds:literal)])?
        $(#[must_use])?
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        before { $($before:tt)* }
        $(ghost_before { $($ghost_before:tt)* })?
        while ($condition:expr) invariant($($invariant:tt)*) $(decreases($($decreases:tt)*))? { $($loop_body:tt)* }
        $(ghost_loop { $($ghost_loop:tt)* })?
        $(proof_loop { $($proof_loop:tt)* })?
        $(proof_after { $($proof_after:tt)* })?
        after { $($after:tt)* }
    ) => {
        $(#[doc = $doc])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds)])?
        #[must_use]
        $visibility fn $name($($arguments)*) -> $result {
            $($before)*
            while $condition { $($loop_body)* }
            $($after)*
        }
    };
}

/// Sends the same scanner loop and its invariant to Verus.
#[cfg(verus_keep_ghost)]
macro_rules! verified_loop_function {
    (
        $(#[doc = $doc:expr])*
        $(#[must_use])?
        #[cfg_attr(verus_keep_ghost, verifier::external_body)]
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        before { $($before:tt)* }
        $(ghost_before { $($ghost_before:tt)* })?
        while ($condition:expr) invariant($($invariant:tt)*) $(decreases($($decreases:tt)*))? { $($loop_body:tt)* }
        $(ghost_loop { $($ghost_loop:tt)* })?
        $(proof_loop { $($proof_loop:tt)* })?
        $(proof_after { $($proof_after:tt)* })?
        after { $($after:tt)* }
    ) => {
        verus! {
            $(#[doc = $doc])*
            #[must_use]
            #[cfg_attr(verus_keep_ghost, verifier::external_body)]
            $visibility fn $name($($arguments)*) -> ($result_name: $result)
                $(requires $($precondition)*)?
                ensures $($postcondition)*
            {
                $($before)*
                $($($ghost_before)*)?
                while $condition
                    invariant $($invariant)*
                    $(decreases $($decreases)*)?
                    {
                        $($($ghost_loop)*)?
                        $($loop_body)*
                        $(proof { $($proof_loop)* })?
                    }
                $(proof { $($proof_after)* })?
                $($after)*
            }
        }
    };
    (
        $(#[doc = $doc:expr])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds:literal)])?
        $(#[must_use])?
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        before { $($before:tt)* }
        $(ghost_before { $($ghost_before:tt)* })?
        while ($condition:expr) invariant($($invariant:tt)*) $(decreases($($decreases:tt)*))? { $($loop_body:tt)* }
        $(ghost_loop { $($ghost_loop:tt)* })?
        $(proof_loop { $($proof_loop:tt)* })?
        $(proof_after { $($proof_after:tt)* })?
        after { $($after:tt)* }
    ) => {
        verus! {
            $(#[doc = $doc])*
            #[must_use]
            $visibility fn $name($($arguments)*) -> ($result_name: $result)
                $(requires $($precondition)*)?
                ensures $($postcondition)*
            {
                $($before)*
                $($($ghost_before)*)?
                while $condition
                    invariant $($invariant)*
                    $(decreases $($decreases)*)?
                    {
                        $($($ghost_loop)*)?
                        $($loop_body)*
                        $(proof { $($proof_loop)* })?
                    }
                $(proof { $($proof_after)* })?
                $($after)*
            }
        }
    };
}

/// Emits the contracted Verus form of the same kernel function body.
#[cfg(verus_keep_ghost)]
macro_rules! verified_kernel_function {
    (
        $(#[doc = $doc:expr])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds:literal)])?
        $(#[must_use])?
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        before { $($before:tt)* }
        proof_after { $($proof_after:tt)* }
        after { $($after:tt)* }
    ) => {
        verus! {
            $(#[doc = $doc])*
            #[must_use]
            $visibility fn $name($($arguments)*) -> ($result_name: $result)
                $(requires $($precondition)*)?
                ensures $($postcondition)*
            {
                $($before)*
                proof { $($proof_after)* }
                $($after)*
            }
        }
    };
    (
        $(#[doc = $doc:expr])*
        $(#[must_use])?
        #[cfg_attr(verus_keep_ghost, verifier::external_body)]
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        $body:block
    ) => {
        verus! {
            $(#[doc = $doc])*
            #[must_use]
            #[cfg_attr(verus_keep_ghost, verifier::external_body)]
            $visibility fn $name($($arguments)*) -> ($result_name: $result)
                $(requires $($precondition)*)?
                ensures $($postcondition)*
                $body
        }
    };
    (
        $(#[doc = $doc:expr])*
        $(#[expect(clippy::indexing_slicing, reason = $bounds:literal)])?
        $(#[must_use])?
        $visibility:vis fn $name:ident($($arguments:tt)*) -> $result:ty;
        $(requires($($precondition:tt)*);)?
        ensures($result_name:ident => $($postcondition:tt)*);
        $body:block
    ) => {
        verus! {
            $(#[doc = $doc])*
            #[must_use]
            $visibility fn $name($($arguments)*) -> ($result_name: $result)
                $(requires $($precondition)*)?
                ensures $($postcondition)*
                $body
        }
    };
}
