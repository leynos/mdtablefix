//! Specification and proofs for numeric footnote renumbering.
//!
//! `verus/lib.rs` includes this file in `production_footnotes`; the Cargo build
//! does not compile it. The model defines assignment and rank invariants, then
//! proves encounter-order assignment, sorted-header replay, and block-copy
//! properties. The included production kernel supplies the shared scalar
//! decisions. Native recognition, fence observation, map updates, segmentation,
//! sorting, and rendering remain adapter responsibilities, so these proofs do
//! not establish whole-document idempotence.

use vstd::prelude::*;

verus! {

/// Select an existing label or the next candidate.
///
/// For example, an existing label of 2 remains 2 when the next candidate is 4.
pub open spec fn assigned(old: Option<usize>, next: usize) -> usize {
    match old {
        Some(n) => n,
        None => next,
    }
}

/// Check whether the map assigns rank `k` to some identifier.
pub open spec fn has_rank(m: Map<usize, usize>, k: usize) -> bool {
    exists|a: usize| m.dom().contains(a) && #[trigger] m[a] == k
}

/// A label is the one-based rank of a distinct source identifier.
pub open spec fn ranks(m: Map<usize, usize>, n: nat) -> bool {
    &&& forall|a: usize| m.dom().contains(a) ==> 1 <= #[trigger] m[a] <= n
    &&& forall|a: usize, b: usize| m.dom().contains(a) && m.dom().contains(b)
        && #[trigger] m[a] == #[trigger] m[b] ==> a == b
    &&& forall|k: usize| 1 <= k <= n ==> #[trigger] has_rank(m, k)
}

/// Return an identifier's rank when the map contains it.
pub open spec fn lookup(m: Map<usize, usize>, id: usize) -> Option<usize> {
    if m.dom().contains(id) { Some(m[id]) } else { None }
}

/// Insert an identifier with its next rank, preserving an existing assignment.
pub open spec fn extend(m: Map<usize, usize>, id: usize, n: nat) -> Map<usize, usize> {
    m.insert(id, assigned(lookup(m, id), (n + 1) as usize))
}

/// Prove that one model assignment preserves consecutive injective ranks.
///
/// This requires `n < usize::MAX` and does not prove native map updates.
pub proof fn lemma_assignment(m: Map<usize, usize>, id: usize, n: nat)
    requires ranks(m, n), n < usize::MAX,
    ensures
        ranks(extend(m, id, n), if m.dom().contains(id) { n } else { n + 1 }),
        forall|a: usize| m.dom().contains(a) ==> #[trigger] extend(m, id, n)[a] == m[a],
{
    let next = extend(m, id, n);
    if m.dom().contains(id) {
        assert(next =~= m);
    } else {
        assert forall|k: usize| 1 <= k <= n + 1 implies
            #[trigger] has_rank(next, k) by {
            if k <= n {
                assert(has_rank(m, k));
                let a = choose|a: usize| m.dom().contains(a) && #[trigger] m[a] == k;
                assert(next[a] == k);
            } else {
                assert(next[id] == k);
            }
        }
    }
}

/// The trace contains references first, then definition-only encounters.
/// Repeated labels (including definition headers) retain their first rank.
pub open spec fn scan(events: Seq<usize>) -> (Map<usize, usize>, nat, Seq<usize>)
    decreases events.len(),
{
    if events.len() == 0 {
        (Map::empty(), 0, Seq::empty())
    } else {
        let (m, n, trace) = scan(events.drop_last());
        let id = events.last();
        let next = extend(m, id, n);
        (next, if m.dom().contains(id) { n } else { n + 1 }, trace.push(next[id]))
    }
}


pub proof fn lemma_encounter_order(events: Seq<usize>)
    requires events.len() < usize::MAX,
    ensures
        scan(events).1 <= events.len(),
        ranks(scan(events).0, scan(events).1),
        scan(events).2.len() == events.len(),
        forall|i: int| 0 <= i < events.len() ==>
            scan(events).0.dom().contains(#[trigger] events[i])
            && scan(events).2[i] == scan(events).0[events[i]],
        scan(scan(events).2).2 == scan(events).2,
        scan(scan(events).2).1 == scan(events).1,
        forall|k: usize| #[trigger] scan(scan(events).2).0.dom().contains(k)
            <==> 1 <= k <= scan(events).1,
        forall|k: usize| 1 <= k <= scan(events).1 ==>
            #[trigger] scan(scan(events).2).0[k] == k,
    decreases events.len(),
{
    if events.len() == 0 {
        assert(scan(events).2 == Seq::<usize>::empty());
        return;
    }
    let prefix = events.drop_last();
    lemma_encounter_order(prefix);
    let (m, n, trace) = scan(prefix);
    let id = events.last();
    lemma_assignment(m, id, n);
    let next = extend(m, id, n);
    let k = next[id];
    let updated = trace.push(k);
    assert(scan(events).2 == updated);
    assert(scan(events).0 == next);
    assert(updated.drop_last() == trace);
    assert(updated.last() == k);
    assert forall|i: int| 0 <= i < events.len() implies
        next.dom().contains(#[trigger] events[i]) && updated[i] == next[events[i]] by {
        if i < prefix.len() {
            assert(events[i] == prefix[i]);
            assert(m.dom().contains(prefix[i]));
            assert(trace[i] == m[prefix[i]]);
        } else {
            assert(events[i] == id);
        }
    }
    let replay = scan(trace).0;
    if m.dom().contains(id) {
        assert(1 <= m[id] <= n);
        assert(replay[k] == k);
    } else {
        assert(k == n + 1);
    }
    assert(extend(replay, k, n)[k] == k);
    assert(scan(updated).2 == updated);
}

/// Definition-only numbers have no gaps above the number of references.
/// Repeated definitions of the same label are permitted.
pub open spec fn ordered(defs: Seq<usize>, refs: nat) -> bool {
    forall|i: int| 0 <= i < defs.len() ==> (
        1 <= #[trigger] defs[i]
        && (i == 0 || defs[i - 1] <= defs[i])
        && (defs[i] <= refs + 1 || (i > 0 && defs[i] <= defs[i - 1] + 1))
    )
}

/// Replaying the settled reference stream followed by sorted definition
/// headers cannot introduce a fresh gap or alter a reference assignment.
pub proof fn lemma_reordered_fixed_point(refs: Seq<usize>, defs: Seq<usize>)
    requires
        refs.len() + defs.len() < usize::MAX,
        ordered(defs, scan(refs).1),
    ensures
        scan(scan(refs).2 + defs).2 == scan(refs).2 + defs,
        scan(scan(refs).2 + defs).1 >= scan(refs).1,
        defs.len() > 0 ==> scan(scan(refs).2 + defs).1 >= defs.last(),
    decreases defs.len(),
{
    lemma_encounter_order(refs);
    let r = scan(refs).2;
    if defs.len() == 0 {
        assert(r + defs == r);
        return;
    }
    let prev = defs.drop_last();
    assert forall|i: int| 0 <= i < prev.len() implies (
        1 <= #[trigger] prev[i]
        && (i == 0 || prev[i - 1] <= prev[i])
        && (prev[i] <= scan(refs).1 + 1 || (i > 0 && prev[i] <= prev[i - 1] + 1))
    ) by {
        assert(prev[i] == defs[i]);
        if i > 0 { assert(prev[i - 1] == defs[i - 1]); }
    }
    lemma_reordered_fixed_point(refs, prev);
    let k = defs.last();
    let prefix = r + prev;
    let (m, n, trace) = scan(prefix);
    lemma_encounter_order(prefix);
    assert(scan(trace).0 == m);
    if prev.len() > 0 {
        assert(prev.last() == defs[defs.len() - 2]);
    }
    assert(defs[defs.len() - 1] == k);
    assert(1 <= k <= n + 1);
    if k <= n {
        assert(m.dom().contains(k));
        assert(m[k] == k);
    } else {
        assert(!m.dom().contains(k));
    }
    assert(extend(m, k, n)[k] == k);
    assert((r + defs).drop_last() == prefix);
    assert((r + defs).last() == k);
    assert(prefix.push(k) == r + defs);
}

/// The sort adapter returns source indices in key order. It may permute
/// duplicate labels, but cannot lose a definition or invent a new one.
pub proof fn lemma_sorted_permutation(refs: Seq<usize>, headers: Seq<usize>, indices: Seq<int>)
    requires
        refs.len() + headers.len() < usize::MAX,
        indices.len() == headers.len(),
        forall|j: int| 0 <= j < headers.len() ==> #[trigger] indices.contains(j),
        forall|i: int| 0 <= i < indices.len() ==> 0 <= #[trigger] indices[i] < headers.len(),
        forall|i: int, j: int| 0 <= i < j < indices.len() ==>
            scan(refs + headers).0[headers[#[trigger] indices[i]]]
                <= scan(refs + headers).0[headers[#[trigger] indices[j]]],
    ensures ({
        let defs = indices.map_values(|i: int| scan(refs + headers).0[headers[i]]);
        ordered(defs, scan(refs).1)
        && scan(scan(refs).2 + defs).2 == scan(refs).2 + defs
    }),
{
    let events = refs + headers;
    lemma_encounter_order(events);
    lemma_encounter_order(refs);
    let (m, n, trace) = scan(events);
    let defs = indices.map_values(|i: int| m[headers[i]]);
    let r = scan(refs).1;
    lemma_prefix(refs, headers);
    assert forall|i: int| 0 <= i < defs.len() implies (
        1 <= #[trigger] defs[i]
        && (i == 0 || defs[i - 1] <= defs[i])
        && (defs[i] <= r + 1 || (i > 0 && defs[i] <= defs[i - 1] + 1))
    ) by {
        assert(events[refs.len() + indices[i]] == headers[indices[i]]);
        assert(m.dom().contains(headers[indices[i]]));
        assert(defs[i] == m[headers[indices[i]]]);
        if i > 0 { assert(defs[i - 1] == m[headers[indices[i - 1]]]); }
        if defs[i] > r + 1 {
            let k = (defs[i] - 1) as usize;
            assert(has_rank(m, k));
            let id = choose|id: usize| m.dom().contains(id) && #[trigger] m[id] == k;
            assert(headers.contains(id));
            let h = choose|h: int| 0 <= h < headers.len() && headers[h] == id;
            assert(indices.contains(h));
            let j = choose|j: int| 0 <= j < indices.len() && indices[j] == h;
            assert(j < i);
            assert(k <= defs[i - 1]);
        }
    }
    lemma_reordered_fixed_point(refs, defs);
}

/// Any rank above the reference prefix must belong to a definition.
pub proof fn lemma_prefix(refs: Seq<usize>, headers: Seq<usize>)
    requires refs.len() + headers.len() < usize::MAX,
    ensures forall|id: usize| scan(refs + headers).0.dom().contains(id)
        && #[trigger] scan(refs + headers).0[id] > scan(refs).1 ==> headers.contains(id),
    decreases headers.len(),
{
    let events = refs + headers;
    lemma_encounter_order(events);
    if headers.len() == 0 {
        assert(events == refs);
    } else {
        let prev = headers.drop_last();
        lemma_prefix(refs, prev);
        assert(events.drop_last() == refs + prev);
        assert(events.last() == headers.last());
        assert forall|id: usize| scan(events).0.dom().contains(id)
            && #[trigger] scan(events).0[id] > scan(refs).1 implies headers.contains(id) by {
            if id == headers.last() {
                assert(headers[headers.len() - 1] == id);
            } else {
                assert(scan(events).0[id] == scan(refs + prev).0[id]);
                assert(prev.contains(id));
                let i = choose|i: int| 0 <= i < prev.len() && prev[i] == id;
                assert(headers[i] == id);
            }
        }
    }
}

/// Moving an entire block never rearranges its internal continuation lines.
pub proof fn lemma_block_copy(before: Seq<Seq<char>>, block: Seq<Seq<char>>, after: Seq<Seq<char>>)
    ensures (before + block + after).subrange(before.len() as int,
        (before.len() + block.len()) as int) == block,
{
    assert((before + block + after).subrange(before.len() as int,
        (before.len() + block.len()) as int) =~= block);
}

/// Prove a model witness for references encountered before reversed headers.
///
/// Native block selection and sorting remain outside this lemma.
pub proof fn lemma_reverse_definitions_witness()
{
    let refs = seq![9usize, 3usize];
    lemma_encounter_order(refs);
    reveal_with_fuel(scan, 4);
    assert(refs.drop_last() == seq![9usize]);
    assert(scan(refs).2 =~= seq![1usize, 2usize]);
    let headers = seq![3usize, 9usize];
    let indices = seq![1int, 0int];
    let m = scan(refs + headers).0;
    lemma_encounter_order(refs + headers);
    assert((refs + headers).drop_last().drop_last() == refs);
    assert((refs + headers).drop_last().last() == 3usize);
    assert((refs + headers).last() == 9usize);
    assert(m[9usize] == 1 && m[3usize] == 2);
    assert forall|j: int| 0 <= j < headers.len() implies #[trigger] indices.contains(j) by {
        assert(indices[1 - j] == j);
    }
    assert forall|i: int| 0 <= i < indices.len() implies 0 <= #[trigger] indices[i] < headers.len() by {
        assert(i == 0 || i == 1);
    }
    lemma_sorted_permutation(refs, headers, indices);
    let defs = seq![1usize, 2usize];
    assert(ordered(defs, scan(refs).1)) by {
        assert forall|i: int| 0 <= i < defs.len() implies 1 <= #[trigger] defs[i] <= 2 by {
            assert(i == 0 || i == 1);
        }
    }
    lemma_reordered_fixed_point(refs, defs);
    lemma_block_copy(seq![seq!['9']], seq![seq!['3'], seq!['x'], seq!['y']], seq![]);
}

}
