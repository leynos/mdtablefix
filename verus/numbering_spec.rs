//! Induction over candidate lines, block boundaries and pass-through lines.

use vstd::prelude::*;
use crate::containment::{Block, Level};
use crate::marker_spec::{bounded, cut, item, marker, next, render};
use crate::recognition_spec::{one, spec_recognise};
use crate::block_spec::spec_apply;

verus! {
/// Only marker bytes may change. The adapter supplies the leading depth,
/// separator and suffix, or the boundary facts for an unmodified line.
pub enum Line {
    Candidate(usize, Seq<u8>, Seq<u8>, Seq<u8>),
    Boundary(Block, bool),
    Pass(bool),
}

pub struct State {
    pub levels: Seq<Level>,
    pub text: bool,
    pub blank: bool,
}

pub open spec fn valid(line: Line) -> bool {
    match line {
        Line::Candidate(d, m, sep, _) => d < usize::MAX && marker(m, m.len() as int) && sep.len() > 0,
        _ => true,
    }
}

pub open spec fn boundary(s: Seq<Level>, b: Block, blank: bool) -> int {
    choose|k: int| spec_apply(s, b, blank, k)
}

pub proof fn lemma_maximal_exists(s: Seq<Level>, c: usize)
    ensures exists|k: int| crate::list_spec::maximal(s, c, k),
    decreases s.len(),
{
    if s.len() == 0 || s[0].content > c {
        assert(crate::list_spec::maximal(s, c, 0));
    } else {
        lemma_maximal_exists(s.skip(1), c);
        let k = choose|i: int| crate::list_spec::maximal(s.skip(1), c, i);
        assert forall|i: int| 0 <= i < k + 1 implies s[i].content <= c by {
            if i > 0 { assert(s[i] == s.skip(1)[i - 1]); }
        }
        if k + 1 < s.len() { assert(s[k + 1] == s.skip(1)[k]); }
        assert(crate::list_spec::maximal(s, c, k + 1));
    }
}

pub proof fn lemma_boundary(s: Seq<Level>, b: Block, blank: bool, count: nat)
    requires bounded(s, count),
    ensures spec_apply(s, b, blank, boundary(s, b, blank)),
        bounded(s.take(boundary(s, b, blank)), count + 1),
{
    if blank || crate::block_spec::interrupts(b.kind) {
        lemma_maximal_exists(s, b.column);
        let k = choose|i: int| crate::list_spec::maximal(s, b.column, i);
        assert(spec_apply(s, b, blank, k));
    } else {
        crate::marker_spec::lemma_cut_exists(s, b.column);
        assert(spec_apply(s, b, blank, cut(s, b.column)));
    }
    let k = boundary(s, b, blank);
    assert(spec_apply(s, b, blank, k));
    assert forall|i: int| 0 <= i < k implies s.take(k)[i] == s[i] by {}
}

pub open spec fn step(s: State, line: Line) -> (State, Line) {
    match line {
        Line::Candidate(d, m, sep, rest) => {
            if spec_recognise(s.levels, d, s.text, one(m)) {
                let out = render(next(s.levels, d), Seq::empty());
                (State { levels: item(s.levels, d, sep), blank: false, text: true },
                    Line::Candidate(d, out, sep, rest))
            } else {
                (State { levels: s.levels, blank: false, text: true }, line)
            }
        },
        Line::Boundary(b, text) => {
            let k = boundary(s.levels, b, s.blank);
            (State { levels: s.levels.take(k), blank: false, text }, line)
        },
        Line::Pass(blank) => (State { levels: s.levels, blank, text: false }, line),
    }
}

pub proof fn lemma_same_transition(s: State, line: Line, count: nat)
    requires valid(line), bounded(s.levels, count), count + 1 < usize::MAX,
    ensures bounded(step(s, line).0.levels, count + 1),
        event(s, step(s, line).1) == event(s, line),
        valid(step(s, line).1),
        step(s, step(s, line).1) == step(s, line),
{
    match line {
        Line::Candidate(d, m, sep, rest) => {
            if spec_recognise(s.levels, d, s.text, one(m)) {
                crate::marker_spec::lemma_item(s.levels, d, sep, count);
                let n = next(s.levels, d);
                crate::marker_spec::lemma_render_preserves_event(n, Seq::empty());
                crate::marker_spec::lemma_cut_exists(s.levels, d);
                crate::recognition_spec::lemma_render_preserves_itemhood(
                    s.levels, d, cut(s.levels, d), s.text, one(m));
                assert(spec_recognise(s.levels, d, s.text, one(render(n, Seq::empty()))));
            }
        },
        Line::Boundary(b, _) => lemma_boundary(s.levels, b, s.blank, count),
        Line::Pass(_) => {},
    }
}

pub open spec fn canonical(s: State, lines: Seq<Line>) -> Seq<Line>
    decreases lines.len(),
{
    if lines.len() == 0 { Seq::empty() } else {
        let (after, line) = step(s, lines[0]);
        seq![line] + canonical(after, lines.skip(1))
    }
}

pub open spec fn trace(s: State, lines: Seq<Line>) -> Seq<(Event, Option<usize>)>
    decreases lines.len(),
{
    if lines.len() == 0 { Seq::empty() } else {
        let e = event(s, lines[0]);
        seq![(e, emitted(s, e))] + trace(step(s, lines[0]).0, lines.skip(1))
    }
}

pub proof fn lemma_idempotent(s: State, lines: Seq<Line>, count: nat)
    requires bounded(s.levels, count), count + lines.len() < usize::MAX,
        forall|i: int| 0 <= i < lines.len() ==> valid(lines[i]),
    ensures canonical(s, canonical(s, lines)) == canonical(s, lines),
        trace(s, canonical(s, lines)) == trace(s, lines),
    decreases lines.len(),
{
    if lines.len() > 0 {
        lemma_same_transition(s, lines[0], count);
        let (after, head) = step(s, lines[0]);
        assert forall|i: int| 0 <= i < lines.skip(1).len() implies valid(lines.skip(1)[i]) by {
            assert(lines.skip(1)[i] == lines[i + 1]);
        }
        lemma_idempotent(after, lines.skip(1), count + 1);
        let result = canonical(s, lines);
        assert(result[0] == head);
        assert(result.skip(1) =~= canonical(after, lines.skip(1)));
    }
}
}

verus! {
/// Relate the mutable block transition to the unique cut used by the fold.
pub fn check_block_transition(levels: &mut Vec<Level>, block: Block, blank: bool)
    ensures final(levels)@ == old(levels)@.take(boundary(old(levels)@, block, blank)),
{
    let ghost before = levels@;
    let k = crate::containment::apply_block(levels, block, blank);
    proof {
        let j = boundary(before, block, blank);
        assert(spec_apply(before, block, blank, j));
        if blank || crate::block_spec::interrupts(block.kind) {
            crate::list_spec::lemma_block_ends_uncontaining(before, block.column, k as int);
            crate::list_spec::lemma_block_ends_uncontaining(before, block.column, j);
        } else {
            crate::marker_spec::lemma_cut(before, block.column, k as int);
            crate::marker_spec::lemma_cut(before, block.column, j);
        }
    }
}

/// Exercise the actual renderer, scanner and paragraph-interruption predicate
/// at a common depth on the same initial stack.
pub fn check_item_round_trip(levels: &mut Vec<Level>, depth: usize, sep: &[u8], text: bool, body: &[u8], count: usize)
    requires bounded(old(levels)@, count as nat), count + 1 < usize::MAX,
        depth < usize::MAX, spec_recognise(old(levels)@, depth, text, one(body@)),
{
    let ghost original = levels@;
    let mut again = levels.clone();
    let n = crate::marker::next_number(levels, depth, sep);
    proof {
        crate::marker_spec::lemma_item(original, depth, sep@, count as nat);
        crate::marker_spec::lemma_cut_exists(original, depth);
        crate::recognition_spec::lemma_render_preserves_itemhood(
            original, depth, cut(original, depth), text, one(body@));
        crate::marker_spec::lemma_render_preserves_event(n, Seq::empty());
    }
    let marker = crate::marker::render_marker(n);
    assert(marker@ =~= render(n, Seq::empty()));
    let end = crate::marker::marker_end(&marker);
    assert(end == marker.len() && end > 0);
    let is_one = crate::recognition::starts_at_one(&marker);
    let accepted = crate::recognition::recognise_numbered(&again, depth, text, is_one);
    assert(accepted);
    let repeated = crate::marker::next_number(&mut again, depth, sep);
    assert(repeated == n && again@ == levels@);
}

pub fn witness_outdent_and_restart() {
    let sep = [32u8];
    let mut levels = Vec::new();
    proof { crate::marker_spec::lemma_cut(levels@, 0, 0); }
    let first = crate::marker::next_number(&mut levels, 0, &sep);
    proof { crate::marker_spec::lemma_cut(levels@, 0, 1); }
    let second = crate::marker::next_number(&mut levels, 0, &sep);
    proof { crate::marker_spec::lemma_cut(levels@, 3, 1); }
    let child = crate::marker::next_number(&mut levels, 3, &sep);
    proof { crate::marker_spec::lemma_cut(levels@, 3, 2); }
    let sibling = crate::marker::next_number(&mut levels, 3, &sep);
    proof { crate::marker_spec::lemma_cut(levels@, 0, 1); }
    let third = crate::marker::next_number(&mut levels, 0, &sep);
    assert(first == 1 && second == 2 && child == 1 && sibling == 2 && third == 3);
    assert(levels.len() == 1 && levels@[0].depth == 0);
    assert(levels@[0].content > 0);
    let b = Block { kind: crate::containment::Kind::Paragraph, column: 0 };
    let ghost before = levels@;
    let k = crate::containment::apply_block(&mut levels, b, true);
    if k > 0 { assert(before[0].content <= 0); }
    proof { crate::marker_spec::lemma_cut(levels@, 0, 0); }
    let restart = crate::marker::next_number(&mut levels, 0, &sep);
    assert(restart == 1);
}
}

verus! {
/// Strip the source marker and payload. The counter needs only the
/// structural event and the previous stack, including the blank flag.
pub enum Event {
    Item(usize, Seq<u8>),
    Lazy,
    Block(Block, bool),
    Pass(bool),
}

pub open spec fn event(s: State, line: Line) -> Event {
    match line {
        Line::Candidate(d, m, sep, _) => {
            if spec_recognise(s.levels, d, s.text, one(m)) {
                Event::Item(d, sep)
            } else { Event::Lazy }
        },
        Line::Boundary(b, text) => Event::Block(b, text),
        Line::Pass(blank) => Event::Pass(blank),
    }
}

pub open spec fn emitted(s: State, e: Event) -> Option<usize> {
    match e {
        Event::Item(d, _) => Some(next(s.levels, d)),
        _ => None,
    }
}

/// Equal events advance to equal states even with different numeric
/// spellings and different payloads.
pub proof fn lemma_numbers_depend_on_events(s: State, a: Line, b: Line)
    requires event(s, a) == event(s, b),
    ensures step(s, a).0 == step(s, b).0,
{}

pub open spec fn events(s: State, lines: Seq<Line>) -> Seq<Event>
    decreases lines.len(),
{
    if lines.len() == 0 { Seq::empty() } else {
        seq![event(s, lines[0])] + events(step(s, lines[0]).0, lines.skip(1))
    }
}

/// Arbitrary source spellings and payloads that produce the same events
/// yield identical number traces, including after a restart.
pub proof fn lemma_canonical_numbering(s: State, a: Seq<Line>, b: Seq<Line>)
    requires events(s, a) == events(s, b),
    ensures trace(s, a) == trace(s, b),
    decreases a.len(),
{
    if a.len() > 0 && b.len() > 0 {
        assert(events(s, a)[0] == event(s, a[0]));
        assert(events(s, b)[0] == event(s, b[0]));
        lemma_numbers_depend_on_events(s, a[0], b[0]);
        let after = step(s, a[0]).0;
        assert(events(s, a).skip(1) =~= events(after, a.skip(1)));
        assert(events(s, b).skip(1) =~= events(after, b.skip(1)));
        lemma_canonical_numbering(after, a.skip(1), b.skip(1));
    }
}

pub fn witness_separated_paragraph() {
    let sep = [32u8];
    let mut levels = Vec::new();
    proof { crate::marker_spec::lemma_cut(levels@, 0, 0); }
    let first = crate::marker::next_number(&mut levels, 0, &sep);
    proof { crate::marker_spec::lemma_cut(levels@, 0, 1); }
    let second = crate::marker::next_number(&mut levels, 0, &sep);
    let ghost before = levels@;
    assert(before[0].content > 0);
    let b = Block { kind: crate::containment::Kind::Paragraph, column: 0 };
    let k = crate::containment::apply_block(&mut levels, b, true);
    if k > 0 { assert(before[0].content <= 0); }
    proof { crate::marker_spec::lemma_cut(levels@, 0, 0); }
    let restart = crate::marker::next_number(&mut levels, 0, &sep);
    assert(first == 1 && second == 2 && restart == 1);
}
}
