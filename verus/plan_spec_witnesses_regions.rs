//! The two region-sequence witnesses issue #486 names explicitly.
//!
//! The issue's non-vacuity section asks for a four-backtick opener with an
//! interior three-backtick line and, respectively, a four-backtick closer and a
//! three-backtick closer: the first must classify `[Delim, Literal, Delim]` and
//! the second `[Delim, Literal, Literal]`. The other block witnesses reach the
//! same regions through a prose interior or through a compression pair, so
//! neither states these exact sequences.
//!
//! They live in their own file because each witness names its three-line
//! sequence twice — once in the hypothesis and once in the conclusion — and
//! adding both to `verus/plan_spec_witnesses.rs` would put that file over the
//! 400-line ceiling `AGENTS.md` sets. The split is by fixture: these two share
//! the interior three-backtick line, which is the line the whole issue is
//! about, and a reader looking for it should find it in one place.

use crate::fence_spec::{spec_closes, spec_fence_next, spec_fence_region, spec_regions_seeded, spec_state_seeded};
use crate::production_fence::{LineFeatures, Region};

use super::{spec_witness_bare_backticks, spec_witness_opener};

use vstd::prelude::*;

verus! {

/// A four-backtick block closed by a four-backtick line keeps its interior
/// literal and reports `[Delim, Literal, Delim]`.
///
/// This is the issue's first requested sequence. The interior three-backtick
/// line is the delicate one: under the opening four-backtick run it is literal
/// content, not a closer, which is exactly the distinction that issue #480
/// got wrong.
proof fn lemma_witness_four_backtick_block_region_sequence()
    ensures
        spec_regions_seeded(
            Seq::<LineFeatures>::empty().push(spec_witness_bare_backticks(4)).push(
                spec_witness_bare_backticks(3),
            ).push(spec_witness_bare_backticks(4)),
            3,
            None,
        ) == Seq::<Region>::empty().push(Region::Delim).push(Region::Literal).push(
            Region::Delim,
        ),
{
    let source = Seq::<LineFeatures>::empty().push(spec_witness_bare_backticks(4)).push(
        spec_witness_bare_backticks(3),
    ).push(spec_witness_bare_backticks(4));
    reveal_with_fuel(spec_state_seeded, 8);
    reveal_with_fuel(spec_regions_seeded, 4);
    reveal(spec_fence_region);
    reveal(spec_fence_next);
    reveal(spec_closes);
    assert(spec_state_seeded(source, 0, None).is_none());
    assert(spec_fence_region(None, source[0]) == Region::Delim);
    assert(spec_regions_seeded(source, 1, None) == Seq::<Region>::empty().push(Region::Delim));
    assert(!spec_closes(spec_witness_opener(), source[1]));
    assert(spec_fence_region(Some(spec_witness_opener()), source[1]) == Region::Literal);
    assert(spec_regions_seeded(source, 2, None) == Seq::<Region>::empty().push(Region::Delim).push(
        Region::Literal,
    ));
    assert(spec_closes(spec_witness_opener(), source[2]));
    assert(spec_fence_region(Some(spec_witness_opener()), source[2]) == Region::Delim);
    assert(spec_regions_seeded(source, 3, None) == Seq::<Region>::empty().push(Region::Delim).push(
        Region::Literal,
    ).push(Region::Delim));
}

/// The same block closed by a three-backtick line keeps both trailing lines
/// literal and reports `[Delim, Literal, Literal]`.
///
/// This is the issue's second requested sequence, and the pair is the point: a
/// three-backtick line cannot close a four-backtick opener, so the block never
/// closes and the final line stays literal. A proof that allowed a shorter run
/// to close would report `[Delim, Literal, Delim]` here and pass the first
/// witness unchanged, which is why both sequences are stated.
proof fn lemma_witness_short_closer_keeps_the_tail_literal()
    ensures
        spec_regions_seeded(
            Seq::<LineFeatures>::empty().push(spec_witness_bare_backticks(4)).push(
                spec_witness_bare_backticks(3),
            ).push(spec_witness_bare_backticks(3)),
            3,
            None,
        ) == Seq::<Region>::empty().push(Region::Delim).push(Region::Literal).push(
            Region::Literal,
        ),
{
    let source = Seq::<LineFeatures>::empty().push(spec_witness_bare_backticks(4)).push(
        spec_witness_bare_backticks(3),
    ).push(spec_witness_bare_backticks(3));
    reveal_with_fuel(spec_state_seeded, 8);
    reveal_with_fuel(spec_regions_seeded, 4);
    reveal(spec_fence_region);
    reveal(spec_fence_next);
    reveal(spec_closes);
    assert(spec_state_seeded(source, 0, None).is_none());
    assert(spec_fence_region(None, source[0]) == Region::Delim);
    assert(spec_regions_seeded(source, 1, None) == Seq::<Region>::empty().push(Region::Delim));
    assert(!spec_closes(spec_witness_opener(), source[1]));
    assert(spec_fence_region(Some(spec_witness_opener()), source[1]) == Region::Literal);
    assert(spec_regions_seeded(source, 2, None) == Seq::<Region>::empty().push(Region::Delim).push(
        Region::Literal,
    ));
    assert(!spec_closes(spec_witness_opener(), source[2]));
    assert(spec_fence_region(Some(spec_witness_opener()), source[2]) == Region::Literal);
    assert(spec_regions_seeded(source, 3, None) == Seq::<Region>::empty().push(Region::Delim).push(
        Region::Literal,
    ).push(Region::Literal));
}

} // verus!