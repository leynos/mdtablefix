//! Inversion of the ASCII padding used by canonical rendering.
use vstd::prelude::*;

use super::text_spec::*;
verus! {

pub open spec fn normalized(s: Seq<char>) -> bool {
    s.len() == 0 || (s[0] != ' ' && s.last() != ' ')
}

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
