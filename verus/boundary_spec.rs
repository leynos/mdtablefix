//! Byte-level document boundary laws for the production decisions.
//!
//! A logical line excludes LF. A CR at its end is data only under CRLF,
//! where a second CR separates that payload from the LF.

use vstd::prelude::*;

verus! {

pub open spec fn majority(pairs: nat, singles: nat) -> bool { pairs > singles }

pub open spec fn mark() -> Seq<u8> { seq![0xefu8, 0xbbu8, 0xbfu8] }

pub open spec fn offset(s: Seq<u8>) -> int {
    if s.len() >= 3 && s[0] == 0xef && s[1] == 0xbb && s[2] == 0xbf { 3 } else { 0 }
}

pub open spec fn body(s: Seq<u8>) -> Seq<u8> { s.skip(offset(s)) }

pub proof fn lemma_restore_mark(s: Seq<u8>)
    ensures
        (if offset(s) == 0 { body(s) } else { mark() + body(s) }) == s,
        offset(body(s)) == 0 ==> body(body(s)) == body(s),
{
    if offset(s) != 0 {
        assert(mark() =~= s.take(3));
        assert(mark() + body(s) =~= s);
    } else {
        assert(body(s) =~= s);
    }
    if offset(body(s)) == 0 {
        assert(body(body(s)) =~= body(s));
    }
}

pub open spec fn first_lf(s: Seq<u8>) -> nat
    decreases s.len(),
{
    if s.len() == 0 || s[0] == 10 { 0 } else { 1 + first_lf(s.skip(1)) }
}

pub open spec fn clean(line: Seq<u8>, crlf: bool) -> bool {
    (forall|i: int| 0 <= i < line.len() ==> line[i] != 10)
        && (crlf || line.len() == 0 || line.last() != 13)
}

pub open spec fn join(lines: Seq<Seq<u8>>, crlf: bool) -> Seq<u8>
    decreases lines.len(),
{
    if lines.len() == 0 {
        Seq::empty()
    } else {
        lines[0] + (if crlf { seq![13u8, 10u8] } else { seq![10u8] })
            + join(lines.skip(1), crlf)
    }
}

pub open spec fn pair(s: Seq<u8>, i: int) -> bool {
    0 < i < s.len() && s[i - 1] == 13
}

pub open spec fn split(s: Seq<u8>) -> Seq<Seq<u8>>
    decreases s.len(),
{
    let i = first_lf(s) as int;
    if s.len() == 0 { Seq::empty() }
    else if i >= s.len() { seq![s] }
    else {
        seq![s.take(if pair(s, i) { i - 1 } else { i })] + split(s.skip(i + 1))
    }
}

pub open spec fn count(s: Seq<u8>, crlf: bool) -> nat
    decreases s.len(),
{
    let i = first_lf(s) as int;
    if i >= s.len() { 0 }
    else {
        (if crlf == pair(s, i) { 1nat } else { 0nat }) + count(s.skip(i + 1), crlf)
    }
}

proof fn lemma_first_lf(prefix: Seq<u8>, tail: Seq<u8>)
    requires forall|i: int| 0 <= i < prefix.len() ==> prefix[i] != 10,
    ensures first_lf(prefix + seq![10u8] + tail) == prefix.len(),
    decreases prefix.len(),
{
    let s = prefix + seq![10u8] + tail;
    if prefix.len() > 0 {
        assert(s[0] == prefix[0]);
        assert(s.skip(1) =~= prefix.skip(1) + seq![10u8] + tail);
        assert forall|i: int| 0 <= i < prefix.skip(1).len()
            implies prefix.skip(1)[i] != 10 by {
            assert(prefix.skip(1)[i] == prefix[i + 1]);
        }
        lemma_first_lf(prefix.skip(1), tail);
    } else {
        assert(s[0] == 10);
    }
}

pub proof fn lemma_split_join(lines: Seq<Seq<u8>>, crlf: bool)
    requires forall|i: int| 0 <= i < lines.len() ==> clean(lines[i], crlf),
    ensures
        split(join(lines, crlf)) == lines,
        count(join(lines, crlf), crlf) == lines.len(),
        count(join(lines, crlf), !crlf) == 0,
    decreases lines.len(),
{
    let s = join(lines, crlf);
    if lines.len() == 0 {
        assert(lines =~= Seq::<Seq<u8>>::empty());
    } else {
        let line = lines[0];
        let prefix = if crlf { line.push(13u8) } else { line };
        let rest = lines.skip(1);
        let tail = join(rest, crlf);
        assert forall|i: int| 0 <= i < rest.len() implies clean(rest[i], crlf) by {
            assert(rest[i] == lines[i + 1]);
        }
        lemma_split_join(rest, crlf);
        assert(clean(line, crlf));
        assert forall|i: int| 0 <= i < prefix.len() implies prefix[i] != 10 by {
            if i < line.len() { assert(prefix[i] == line[i]); }
        }
        lemma_first_lf(prefix, tail);
        assert(s =~= prefix + seq![10u8] + tail);
        let n = prefix.len() as int;
        assert(pair(s, n) == crlf);
        assert(s.skip(n + 1) =~= tail);
        assert(s.take(line.len() as int) =~= line);
        assert(seq![line] + rest =~= lines);
    }
}


/// Empty documents have no terminator to recover. Otherwise every line votes
/// for the selected style, including a final empty payload line.
pub proof fn lemma_style_readback(lines: Seq<Seq<u8>>, crlf: bool)
    requires forall|i: int| 0 <= i < lines.len() ==> clean(lines[i], crlf),
    ensures majority(count(join(lines, crlf), true), count(join(lines, crlf), false))
        == (crlf && lines.len() > 0),
{
    lemma_split_join(lines, crlf);
}

pub proof fn lemma_mixed_endings() {
    let tie = seq![97u8, 13u8, 10u8, 98u8, 10u8];
    let win = seq![97u8, 13u8, 10u8, 98u8, 13u8, 10u8, 99u8, 10u8];
    reveal_with_fuel(first_lf, 4);
    let b = seq![98u8, 10u8];
    let bc = seq![98u8, 13u8, 10u8, 99u8, 10u8];
    let c = seq![99u8, 10u8];
    assert(tie.skip(3) =~= b);
    assert(win.skip(3) =~= bc);
    assert(bc.skip(3) =~= c);
    assert(b.skip(2) =~= Seq::<u8>::empty());
    assert(c.skip(2) =~= Seq::<u8>::empty());
    assert(first_lf(tie) == 2);
    assert(first_lf(win) == 2);
    assert(first_lf(bc) == 2);
    assert(first_lf(b) == 1);
    assert(first_lf(c) == 1);
    assert(count(Seq::<u8>::empty(), true) == 0);
    assert(count(Seq::<u8>::empty(), false) == 0);
    assert(count(b, true) == 0 && count(b, false) == 1);
    assert(count(c, true) == 0 && count(c, false) == 1);
    assert(count(bc, true) == 1 && count(bc, false) == 1);
    assert(!majority(count(tie, true), count(tie, false)));
    assert(majority(count(win, true), count(win, false)));
}

} // verus!
