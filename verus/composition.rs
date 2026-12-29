//! Conditional composition rule for one fixed configuration.
//!
//! The first traversal checks establishment and preservation at each visited
//! input. The second checks stability where it is needed. No production
//! contract is introduced here. The ledger records which checks remain open.

use vstd::prelude::*;

verus! {

/// A disabled pass is the identity with an always-true normal form.
#[verifier::reject_recursive_types(T)]
pub struct Pipeline<T> {
    pub count: nat,
    pub step: spec_fn(int, T) -> T,
    pub normal: spec_fn(int, T) -> bool,
    pub domain: spec_fn(T) -> bool,
}

spec fn normal<T>(p: Pipeline<T>, i: int, x: T) -> bool { (p.normal)(i, x) }

spec fn step<T>(p: Pipeline<T>, i: int, x: T) -> T { (p.step)(i, x) }

/// The value after applying the first n stages, in order.
spec fn prefix<T>(p: Pipeline<T>, x: T, n: nat) -> T
    decreases n,
{
    if n == 0 { x }
    else { step(p, n - 1, prefix(p, x, (n - 1) as nat)) }
}

/// Check the actual edges of this run, including domain closure.
spec fn checked_edges<T>(p: Pipeline<T>, x: T, n: nat) -> bool
    decreases n,
{
    if n == 0 { (p.domain)(x) }
    else {
        let before = prefix(p, x, (n - 1) as nat);
        let after = prefix(p, x, n);
        checked_edges(p, x, (n - 1) as nat)
            && (p.domain)(after)
            && normal(p, n - 1, after)
            && forall|i: int| 0 <= i < n - 1 && normal(p, i, before)
                ==> #[trigger] normal(p, i, after)
    }
}

/// Induct over the final edge, separating its new form from earlier ones.
proof fn lemma_established_prefix<T>(p: Pipeline<T>, x: T, n: nat)
    requires n <= p.count, checked_edges(p, x, n),
    ensures
        (p.domain)(prefix(p, x, n)),
        forall|i: int| 0 <= i < n ==> #[trigger] normal(p, i, prefix(p, x, n)),
    decreases n,
{
    if n > 0 {
        lemma_established_prefix(p, x, (n - 1) as nat);
    }
}

/// Once every form holds at the common output, each prefix leaves it there.
proof fn lemma_stable_prefix<T>(p: Pipeline<T>, y: T, n: nat)
    requires
        n <= p.count,
        forall|i: int| 0 <= i < p.count ==> #[trigger] normal(p, i, y),
        forall|i: int| 0 <= i < p.count && normal(p, i, y) ==> #[trigger] step(p, i, y) == y,
    ensures prefix(p, y, n) == y,
    decreases n,
{
    if n > 0 {
        lemma_stable_prefix(p, y, (n - 1) as nat);
        assert(step(p, n - 1, y) == y);
    }
}

/// A sufficient condition, with all obligations evaluated explicitly.
/// This implication makes no claim that mdtablefix discharges its antecedent.
proof fn lemma_pipeline_fixed_point<T>(p: Pipeline<T>, x: T)
    ensures ({
        let y = prefix(p, x, p.count);
        let stable = forall|i: int| 0 <= i < p.count && normal(p, i, y)
            ==> #[trigger] step(p, i, y) == y;
        checked_edges(p, x, p.count) && stable ==> prefix(p, y, p.count) == y
    }),
{
    let y = prefix(p, x, p.count);
    if checked_edges(p, x, p.count) && (forall|i: int| 0 <= i < p.count && normal(p, i, y)
        ==> #[trigger] step(p, i, y) == y) {
        lemma_established_prefix(p, x, p.count);
        lemma_stable_prefix(p, y, p.count);
    }
}

/// Non-vacuity of the composition rule for two non-identity stages. The first
/// clears the left bit. The second clears the right bit and keeps the left.
proof fn lemma_two_stages_can_compose() {
    let p = Pipeline {
        count: 2nat,
        step: |i: int, x: (bool, bool)| if i == 0 { (false, x.1) } else { (x.0, false) },
        normal: |i: int, x: (bool, bool)| if i == 0 { !x.0 } else { !x.1 },
        domain: |x: (bool, bool)| true,
    };
    let x = (true, true);
    reveal_with_fuel(prefix, 3);
    reveal_with_fuel(checked_edges, 3);
    assert(checked_edges(p, x, 2));
    let y = prefix(p, x, 2);
    assert(y == (false, false));
    assert forall|i: int| 0 <= i < 2 && normal(p, i, y) implies #[trigger] step(p, i, y) == y by {}
    lemma_pipeline_fixed_point(p, x);
    assert(prefix(p, y, 2) == y);
}

/// Each projection alone is stable. The second invalidates the first form,
/// so the composite flips both bits again on the next traversal.
proof fn lemma_individual_stability_is_insufficient() {
    let p = Pipeline {
        count: 2nat,
        step: |i: int, x: (bool, bool)| if i == 0 { (x.0, x.0) } else { (!x.1, x.1) },
        normal: |i: int, x: (bool, bool)| if i == 0 { x.0 == x.1 } else { x.0 != x.1 },
        domain: |x: (bool, bool)| true,
    };
    assert forall|i: int, x: (bool, bool)| 0 <= i < 2 implies
        step(p, i, #[trigger] step(p, i, x)) == step(p, i, x) by {}
    reveal_with_fuel(prefix, 3);
    reveal_with_fuel(checked_edges, 3);
    let x = (true, true);
    let y = prefix(p, x, 2);
    assert(!normal(p, 0, y));
    assert(!checked_edges(p, x, 2));
    assert(prefix(p, y, 2) != y);
}

} // verus!
