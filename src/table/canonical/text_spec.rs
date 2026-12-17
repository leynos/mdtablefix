//! Specifies escaping, unescaping, splitting, and layout-space operations.
//!
//! These sequence functions are the ghost counterparts used by the
//! executable text helpers in `text.rs`. The escape, row, trim, and delimiter
//! lemma modules use them to state and prove the parser's character-level
//! behaviour.
use vstd::prelude::*;
verus! {

/// Escapes a literal pipe by prefixing it with a backslash.
///
/// All other characters are copied unchanged, so the result preserves arbitrary payloads.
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

/// Decodes each backslash immediately followed by a pipe as one literal pipe.
///
/// Other characters, including backslashes not followed by a pipe, are retained.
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

/// Removes all leading ASCII space characters from a sequence.
///
/// Other whitespace and all non-space characters remain unchanged.
pub open spec fn trim_start(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() > 0 && s[0] == ' ' {
        trim_start(s.drop_first())
    } else {
        s
    }
}

/// Removes all trailing ASCII space characters from a sequence.
///
/// Other whitespace and all non-space characters remain unchanged.
pub open spec fn trim_end(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() > 0 && s.last() == ' ' {
        trim_end(s.drop_last())
    } else {
        s
    }
}

/// Removes leading and trailing ASCII spaces while preserving interior spaces.
pub open spec fn trim(s: Seq<char>) -> Seq<char> {
    trim_end(trim_start(s))
}

/// Constructs a sequence containing exactly n ASCII spaces.
pub open spec fn spaces(n: nat) -> Seq<char> {
    Seq::new(n, |i: int| ' ')
}

/// Splits on unescaped pipes and trims ASCII layout spaces from each cell.
///
/// A backslash immediately before a pipe makes that pipe payload. The final
/// cell is emitted even when it is empty. The current argument is the payload
/// accumulated before scanning s.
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
