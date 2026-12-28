// Include the scalar function forms alongside scanner loop forms.
include!("verified_function_macros.rs");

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
