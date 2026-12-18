//! Proves the character normalization used by malformed-input repair.
//!
//! `filter_breaks` removes CR and LF, while the lemmas establish that this
//! filtering and the `text_spec` trimming operations produce normalized cell
//! payloads. These obligations support `canonical_repair` without extending
//! the render/parse round-trip theorem to malformed input.
use vstd::prelude::*;

use super::{
    model::payload_wf,
    text_spec::{trim, trim_end, trim_start},
};
verus! {

broadcast use vstd::seq_lib::group_seq_properties;

/// Reports whether a character sequence contains neither CR nor LF.
pub open spec fn no_breaks(s: Seq<char>) -> bool {
    forall|i: int| 0 <= i < s.len() ==> s[i] != '\n' && s[i] != '\r'
}

/// Removes every carriage return and line feed while preserving other order.
pub closed spec fn filter_breaks(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() == 0 {
        seq![]
    } else if s[0] == '\n' || s[0] == '\r' {
        filter_breaks(s.drop_first())
    } else {
        seq![s[0]] + filter_breaks(s.drop_first())
    }
}

/// Exposes the first-character recursion equation for line-break filtering.
pub proof fn lemma_filter_step(s: Seq<char>)
    ensures
        filter_breaks(s) == if s.len() == 0 {
            Seq::<char>::empty()
        } else if s[0] == '\n' || s[0] == '\r' {
            filter_breaks(s.drop_first())
        } else {
            seq![s[0]] + filter_breaks(s.drop_first())
        },
{
}

/// Preserves the no-line-break property after removing the first character.
///
/// Requires a nonempty input that already satisfies no_breaks.
pub proof fn lemma_no_breaks_drop_first(s: Seq<char>)
    requires
        s.len() > 0,
        no_breaks(s),
    ensures
        no_breaks(s.drop_first()),
{
    assert forall|i: int| 0 <= i < s.drop_first().len() implies s.drop_first()[i] != '\n'
        && s.drop_first()[i] != '\r' by {
        assert(s.drop_first()[i] == s[i + 1]);
    }
}

/// Preserves the no-line-break property after removing the last character.
///
/// Requires a nonempty input that already satisfies no_breaks.
pub proof fn lemma_no_breaks_drop_last(s: Seq<char>)
    requires
        s.len() > 0,
        no_breaks(s),
    ensures
        no_breaks(s.drop_last()),
{
    assert forall|i: int| 0 <= i < s.drop_last().len() implies s.drop_last()[i] != '\n'
        && s.drop_last()[i] != '\r' by {
        assert(s.drop_last()[i] == s[i]);
    }
}

/// Proves filtering arbitrary text leaves no CR or LF.
pub proof fn lemma_filter_no_breaks(s: Seq<char>)
    ensures
        no_breaks(filter_breaks(s)),
    decreases s.len(),
{
    if s.len() > 0 {
        lemma_filter_no_breaks(s.drop_first());
        if s[0] != '\n' && s[0] != '\r' {
            assert forall|i: int| 0 <= i < filter_breaks(s).len() implies filter_breaks(s)[i]
                != '\n' && filter_breaks(s)[i] != '\r' by {
                if i == 0 {
                    assert(filter_breaks(s)[i] == s[0]);
                } else {
                    assert(filter_breaks(s)[i] == filter_breaks(s.drop_first())[i - 1]);
                }
            }
        } else {
            assert(filter_breaks(s) == filter_breaks(s.drop_first()));
        }
    }
}

/// Proves left trimming preserves line-break freedom and removes edge spaces.
///
/// Requires no_breaks(s).
pub proof fn lemma_trim_start_properties(s: Seq<char>)
    requires
        no_breaks(s),
    ensures
        trim_start(s).len() == 0 || trim_start(s)[0] != ' ',
        no_breaks(trim_start(s)),
    decreases s.len(),
{
    if s.len() > 0 && s[0] == ' ' {
        lemma_no_breaks_drop_first(s);
        lemma_trim_start_properties(s.drop_first());
        assert(trim_start(s) == trim_start(s.drop_first()));
    } else {
        if s.len() > 0 {
            assert(trim_start(s) == s);
        }
        assert(no_breaks(trim_start(s)));
    }
}

/// Proves right trimming preserves line-break freedom and removes edge spaces.
///
/// Requires no_breaks(s).
pub proof fn lemma_trim_end_properties(s: Seq<char>)
    requires
        no_breaks(s),
    ensures
        trim_end(s).len() == 0 || trim_end(s).last() != ' ',
        no_breaks(trim_end(s)),
    decreases s.len(),
{
    if s.len() > 0 && s.last() == ' ' {
        lemma_no_breaks_drop_last(s);
        lemma_trim_end_properties(s.drop_last());
        assert(trim_end(s) == trim_end(s.drop_last()));
    } else {
        if s.len() > 0 {
            assert(trim_end(s) == s);
        }
        assert(no_breaks(trim_end(s)));
    }
}

/// Proves right trimming keeps the first character of a non-space-prefixed cell.
///
/// Requires a nonempty sequence whose first character is not an ASCII space.
pub proof fn lemma_trim_end_preserves_first(s: Seq<char>)
    requires
        s.len() > 0,
        s[0] != ' ',
    ensures
        trim_end(s).len() > 0,
        trim_end(s)[0] == s[0],
    decreases s.len(),
{
    if s.len() > 1 && s.last() == ' ' {
        assert(s.drop_last().len() > 0);
        assert(s.drop_last()[0] == s[0]);
        lemma_trim_end_preserves_first(s.drop_last());
        assert(trim_end(s) == trim_end(s.drop_last()));
    } else {
        assert(trim_end(s) == s);
    }
}

/// Proves trimming arbitrary line-break-free text removes edge ASCII spaces.
///
/// Requires no_breaks(s); the result also remains free of CR and LF.
pub proof fn lemma_trim_properties(s: Seq<char>)
    requires
        no_breaks(s),
    ensures
        trim(s).len() == 0 || (trim(s)[0] != ' ' && trim(s).last() != ' '),
        no_breaks(trim(s)),
{
    lemma_trim_start_properties(s);
    lemma_trim_end_properties(trim_start(s));
    if trim_start(s).len() > 0 {
        assert(trim_start(s)[0] != ' ');
        lemma_trim_end_preserves_first(trim_start(s));
    }
    assert(trim(s) == trim_end(trim_start(s)));
}

/// Establishes the canonical payload predicate after repair normalization.
///
/// No input precondition is needed: CR/LF are filtered, then edge ASCII
/// spaces are trimmed.
pub proof fn lemma_normalize(s: Seq<char>)
    ensures
        payload_wf(trim(filter_breaks(s))),
{
    lemma_filter_no_breaks(s);
    lemma_trim_properties(filter_breaks(s));
    assert(no_breaks(filter_breaks(s)));
    assert(trim(filter_breaks(s)).len() == 0 || (trim(filter_breaks(s))[0] != ' ' && trim(
        filter_breaks(s),
    ).last() != ' '));
}

} // verus!
