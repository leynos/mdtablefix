//! Proves the character-sequence steps used by canonical escaping and splitting.
//!
//! The lemmas establish escape/unescape inversion and how escaped prefixes
//! behave during row splitting. They justify the text operations in
//! `text_spec` and support the rendered-row inversion in `row_lemmas`.
use vstd::prelude::*;

use super::text_spec::{escape, split, unescape};

verus! {

/// Reassociates sequence concatenation using the sequence index axioms.
pub proof fn lemma_seq_concat_assoc<A>(left: Seq<A>, middle: Seq<A>, right: Seq<A>)
    ensures
        (left + middle) + right =~= left + (middle + right),
{
    broadcast use vstd::seq::group_seq_axioms;

    assert(((left + middle) + right).len() == (left + (middle + right)).len());
    assert forall|i: int| 0 <= i < ((left + middle) + right).len() implies ((left + middle)
        + right)[i] == (left + (middle + right))[i] by {
        if i < left.len() {
            assert(((left + middle) + right)[i] == left[i]);
            assert((left + (middle + right))[i] == left[i]);
        } else if i < left.len() + middle.len() {
            assert(((left + middle) + right)[i] == middle[i - left.len()]);
            assert((left + (middle + right))[i] == middle[i - left.len()]);
        } else {
            assert(((left + middle) + right)[i] == right[i - left.len() - middle.len()]);
            assert((left + (middle + right))[i] == right[i - left.len() - middle.len()]);
        }
    }
}

/// Prepends one safe character to the decoder input.
pub proof fn lemma_unescape_cons(c: char, rest: Seq<char>)
    requires
        rest.len() == 0 || rest[0] != '|',
    ensures
        unescape(seq![c] + rest) == seq![c] + unescape(rest),
{
    broadcast use vstd::seq::group_seq_axioms;

    assert((seq![c] + rest).len() == 1 + rest.len());
    assert((seq![c] + rest)[0] == c);
    assert((seq![c] + rest).skip(1) == rest);
    if rest.len() > 0 {
        assert((seq![c] + rest)[1] == rest[0]);
    }
    reveal(unescape);
}

/// Prepends one character that does not begin a split escape.
pub proof fn lemma_split_cons(c: char, rest: Seq<char>, current: Seq<char>)
    requires
        c != '|' && (rest.len() == 0 || rest[0] != '|'),
    ensures
        split(seq![c] + rest, current) == split(rest, current.push(c)),
{
    broadcast use vstd::seq::group_seq_axioms;

    assert((seq![c] + rest).len() == 1 + rest.len());
    assert((seq![c] + rest)[0] == c);
    assert((seq![c] + rest).drop_first() == rest);
    if rest.len() > 0 {
        assert((seq![c] + rest)[1] == rest[0]);
    }
    reveal(split);
}

/// Escaping a non-empty payload never starts with a pipe.
pub proof fn lemma_escape_head(s: Seq<char>)
    requires
        s.len() > 0,
    ensures
        escape(s)[0] != '|',
{
    if s[0] == '|' {
        assert(escape(s)[0] == '\\');
    } else {
        assert(escape(s)[0] == s[0]);
    }
}

/// Decoding the canonical escape restores the payload and makes every emitted
/// pipe preceded by an escape marker.
pub proof fn lemma_escape_unescape(s: Seq<char>)
    ensures
        unescape(escape(s)) == s,
        forall|i: int|
            #![trigger escape(s)[i]]
            0 <= i < escape(s).len() && escape(s)[i] == '|' ==> i > 0 && escape(s)[i - 1] == '\\',
    decreases s.len(),
{
    broadcast use vstd::seq::group_seq_axioms;

    if s.len() > 0 {
        reveal(unescape);
        lemma_escape_unescape(s.drop_first());
        let tail = s.drop_first();
        let escaped_tail = escape(tail);
        assert(escape(s) == (if s[0] == '|' {
            seq!['\\', '|']
        } else {
            seq![s[0]]
        }) + escaped_tail);
        if s[0] == '|' {
            assert((seq!['\\', '|'] + escaped_tail).skip(2) =~= escaped_tail);
            reveal(unescape);
            assert(unescape(seq!['\\', '|'] + escaped_tail) == seq!['|'] + unescape(escaped_tail));
            assert(seq!['|'] + tail == s);
            assert(forall|i: int|
                #![trigger escaped_tail[i]]
                0 <= i < escaped_tail.len() && escaped_tail[i] == '|' ==> i > 0 && escaped_tail[i
                    - 1] == '\\');
            assert(forall|i: int|
                #![trigger escape(s)[i]]
                0 <= i < escape(s).len() && escape(s)[i] == '|' ==> i > 0 && escape(s)[i - 1]
                    == '\\');
        } else {
            lemma_unescape_cons(s[0], escaped_tail);
            assert(unescape(seq![s[0]] + escaped_tail) == seq![s[0]] + unescape(escaped_tail));
            assert(seq![s[0]] + tail == s);
            assert(forall|i: int|
                #![trigger escaped_tail[i]]
                0 <= i < escaped_tail.len() && escaped_tail[i] == '|' ==> i > 0 && escaped_tail[i
                    - 1] == '\\');
            assert(forall|i: int|
                #![trigger escape(s)[i]]
                0 <= i < escape(s).len() && escape(s)[i] == '|' ==> i > 0 && escape(s)[i - 1]
                    == '\\');
        }
    }
}

/// Moving an escaped payload into a split cell preserves the surrounding
/// prefix, including a split escape that crosses the concatenation boundary.
pub proof fn lemma_split_escape_prefix(s: Seq<char>, suffix: Seq<char>, current: Seq<char>)
    requires
        suffix.len() == 0 || suffix[0] != '|',
    ensures
        split(escape(s) + suffix, current) == split(suffix, current + s),
    decreases s.len(),
{
    broadcast use vstd::seq::group_seq_axioms;

    if s.len() > 0 {
        reveal(split);
        lemma_split_escape_prefix(s.drop_first(), suffix, current.push(s[0]));
        let tail = s.drop_first();
        let escaped_tail = escape(tail);
        if s[0] == '|' {
            assert(escape(s) == seq!['\\', '|'] + escaped_tail);
            assert((seq!['\\', '|'] + escaped_tail + suffix).skip(2) =~= escaped_tail + suffix);
            reveal(split);
            assert(split(seq!['\\', '|'] + escaped_tail + suffix, current) == split(
                escaped_tail + suffix,
                current.push('|'),
            ));
            assert(split(escaped_tail + suffix, current.push('|')) == split(
                suffix,
                current.push('|') + tail,
            ));
            assert(current.push('|') + tail == current + s);
        } else {
            assert(escape(s) == seq![s[0]] + escaped_tail);
            if tail.len() > 0 {
                lemma_escape_head(tail);
                assert((escaped_tail + suffix)[0] == escaped_tail[0]);
                assert((escaped_tail + suffix)[0] != '|');
            } else if suffix.len() > 0 {
                assert((escaped_tail + suffix)[0] == suffix[0]);
                assert((escaped_tail + suffix)[0] != '|');
            }
            lemma_seq_concat_assoc(seq![s[0]], escaped_tail, suffix);
            lemma_split_cons(s[0], escaped_tail + suffix, current);
            assert((seq![s[0]] + escaped_tail) + suffix == seq![s[0]] + (escaped_tail + suffix));
            assert(split(seq![s[0]] + escaped_tail + suffix, current) == split(
                escaped_tail + suffix,
                current.push(s[0]),
            ));
            assert(split(escaped_tail + suffix, current.push(s[0])) == split(
                suffix,
                current.push(s[0]) + tail,
            ));
            assert(current.push(s[0]) + tail == current + s);
        }
    }
}

} // verus!
