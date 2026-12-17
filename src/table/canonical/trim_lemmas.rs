//! Proves that canonical layout padding disappears when cells are parsed.
//!
//! The lemmas characterize normalized payloads and show how `text_spec`
//! trimming removes arbitrary leading and trailing ASCII padding while
//! preserving the cell contents. `row_lemmas` uses this result to invert the
//! renderer's padded cells.
use vstd::prelude::*;

use super::text_spec::*;
verus! {

/// Reports whether a cell has no leading or trailing ASCII space.
///
/// The empty sequence is normalized. Interior spaces are permitted.
pub open spec fn normalized(s: Seq<char>) -> bool {
    s.len() == 0 || (s[0] != ' ' && s.last() != ' ')
}

/// Shows that leading padding spaces do not affect left trimming.
///
/// For any payload and natural padding count, trimming spaces(n) + s
/// equals trimming s; no normalization precondition is needed.
pub proof fn lemma_trim_start_spaces(s: Seq<char>, n: nat)
    ensures
        trim_start(spaces(n) + s) == trim_start(s),
    decreases n,
{
    if n > 0 {
        assert((spaces(n) + s).drop_first() =~= spaces((n - 1) as nat) + s);
        lemma_trim_start_spaces(s, (n - 1) as nat);
    } else {
        assert(spaces(n) + s =~= s);
    }
}

/// Shows that trailing padding spaces do not affect right trimming.
///
/// For any payload and natural padding count, trimming s + spaces(n)
/// equals trimming s; no normalization precondition is needed.
pub proof fn lemma_trim_end_spaces(s: Seq<char>, n: nat)
    ensures
        trim_end(s + spaces(n)) == trim_end(s),
    decreases n,
{
    if n > 0 {
        assert((s + spaces(n)).drop_last() =~= s + spaces((n - 1) as nat));
        lemma_trim_end_spaces(s, (n - 1) as nat);
    } else {
        assert(s + spaces(n) =~= s);
    }
}

/// Proves a sequence consisting only of spaces trims to the empty sequence.
///
/// Holds for every natural sequence length, including zero.
pub proof fn lemma_trim_spaces(n: nat)
    ensures
        trim_start(spaces(n)) == Seq::<char>::empty(),
        trim_end(spaces(n)) == Seq::<char>::empty(),
    decreases n,
{
    if n > 0 {
        assert(spaces(n).drop_first() =~= spaces((n - 1) as nat));
        assert(spaces(n).drop_last() =~= spaces((n - 1) as nat));
        lemma_trim_spaces((n - 1) as nat);
    }
}

/// Proves layout padding disappears around a normalized cell payload.
///
/// Requires normalized(s). Any natural number of leading and trailing
/// spaces is removed, leaving exactly s.
pub proof fn lemma_padding(s: Seq<char>, left: nat, right: nat)
    requires
        normalized(s),
    ensures
        trim(spaces(left) + s + spaces(right)) == s,
{
    assert(spaces(left) + s + spaces(right) =~= spaces(left) + (s + spaces(right)));
    lemma_trim_start_spaces(s + spaces(right), left);
    if s.len() == 0 {
        assert(s + spaces(right) =~= spaces(right));
        lemma_trim_spaces(right);
    } else {
        assert(trim_start(s + spaces(right)) == s + spaces(right));
        lemma_trim_end_spaces(s, right);
    }
}

} // verus!
