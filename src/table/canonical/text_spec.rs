//! Character-sequence semantics for escaping and layout padding.
use vstd::prelude::*;
verus! {

pub open spec fn escape(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() == 0 {
        seq![]
    } else {
        (if s[0] == '|' {
            seq!['\\', '|']
        } else {
            seq![s[0]]
        }) + escape(s.drop_first())
    }
}

pub open spec fn unescape(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() == 0 {
        seq![]
    } else if s.len() > 1 && s[0] == '\\' && s[1] == '|' {
        seq!['|'] + unescape(s.skip(2))
    } else {
        seq![s[0]] + unescape(s.drop_first())
    }
}

pub open spec fn trim_start(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() > 0 && s[0] == ' ' {
        trim_start(s.drop_first())
    } else {
        s
    }
}

pub open spec fn trim_end(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() > 0 && s.last() == ' ' {
        trim_end(s.drop_last())
    } else {
        s
    }
}

pub open spec fn trim(s: Seq<char>) -> Seq<char> {
    trim_end(trim_start(s))
}

pub open spec fn spaces(n: nat) -> Seq<char> {
    Seq::new(n, |i: int| ' ')
}

pub open spec fn split(s: Seq<char>, current: Seq<char>) -> Seq<Seq<char>>
    decreases s.len(),
{
    if s.len() == 0 {
        seq![trim(current)]
    } else if s.len() > 1 && s[0] == '\\' && s[1] == '|' {
        split(s.skip(2), current.push('|'))
    } else if s[0] == '|' {
        seq![trim(current)] + split(s.drop_first(), seq![])
    } else {
        split(s.drop_first(), current.push(s[0]))
    }
}

} // verus!
