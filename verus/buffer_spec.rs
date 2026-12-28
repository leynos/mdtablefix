//! Conservation at the hand-off from table buffering to rendering.

use vstd::prelude::*;
use crate::production_buffer::*;

verus! {

/// Each output position denotes the source chunk that the renderer receives.
/// The cursor is ghost state. The live formatter keeps no second copy of text.
spec fn accounts(emitted: Seq<String>, state: TableRun, source: Seq<String>, cursor: int) -> bool {
    0 <= cursor <= source.len() && emitted + state.pending() == source.take(cursor)
}

/// Appending one candidate advances the cursor exactly once.
fn push_step(state: &mut TableRun, line: String, Ghost(emitted): Ghost<Seq<String>>,
    Ghost(source): Ghost<Seq<String>>, Ghost(cursor): Ghost<int>)
    requires
        accounts(emitted, *old(state), source, cursor),
        cursor < source.len(),
        source[cursor] == line,
    ensures accounts(emitted, *final(state), source, cursor + 1),
{
    push_line(state, line);
    assert(source.take(cursor + 1) =~= source.take(cursor).push(line));
    assert(emitted + state.pending() =~= source.take(cursor + 1));
}

/// An intermediate release transfers the pending suffix without moving the cursor.
fn flush_step(state: &mut TableRun, Ghost(emitted): Ghost<Seq<String>>,
    Ghost(source): Ghost<Seq<String>>, Ghost(cursor): Ghost<int>) -> (batch: Option<Vec<String>>)
    requires accounts(emitted, *old(state), source, cursor),
    ensures
        accounts(emitted + released(batch), *final(state), source, cursor),
        final(state).pending().len() == 0,
{
    flush(state)
}

/// Abstract rendering keeps the proof independent of table substitutions.
uninterp spec fn transform(input: Seq<String>) -> Seq<String>;

/// At end of input the renderer receives exactly the remaining suffix.
fn finish_step(state: &mut TableRun, Ghost(emitted): Ghost<Seq<String>>,
    Ghost(source): Ghost<Seq<String>>) -> (batch: Option<Vec<String>>)
    requires accounts(emitted, *old(state), source, source.len() as int),
    ensures
        emitted + released(batch) == source,
        transform(emitted + released(batch)) == transform(source),
        final(state).pending().len() == 0,
{
    assert(source.take(source.len() as int) =~= source);
    finish(state)
}

/// Exercise the actual transitions on two runs with different source positions.
fn lemma_buffer_reaches_nonempty_output(first: String, last: String) {
    let ghost source = seq![first, last];
    let mut state = TableRun::Streaming;
    let ghost empty = Seq::<String>::empty();
    assert(source.take(0) =~= empty);
    push_step(&mut state, first, Ghost(empty), Ghost(source), Ghost(0int));
    let before = flush_step(&mut state, Ghost(empty), Ghost(source), Ghost(1int));
    let ghost prefix = empty + released(before);
    push_step(&mut state, last, Ghost(prefix), Ghost(source), Ghost(1int));
    let tail = finish_step(&mut state, Ghost(prefix), Ghost(source));
    assert((prefix + released(tail)).len() == 2);
    assert(released(tail).len() == 1);
}

}
