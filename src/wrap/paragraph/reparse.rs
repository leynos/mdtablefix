//! Shared decisions at paragraph emission and reparse.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../../verified_kernel_macros.rs");

#[cfg(verus_keep_ghost)]
verus! {
/// Match the same ASCII suffix on either the byte or the scalar view.
pub open spec fn space_pair<T>(s: Seq<T>, space: T) -> bool {
    s.len() >= 2 && s[s.len() - 1] == space && s[s.len() - 2] == space
}

/// Continuations fold only when every byte is a space and width is below four.
pub open spec fn foldable(prefix: Seq<u8>) -> bool {
    prefix.len() < 4 && forall|i: int| 0 <= i < prefix.len() ==> prefix[i] == 32
}

/// Two trailing spaces constitute a hard break.
pub open spec fn marked(s: Seq<char>) -> bool {
    space_pair(s, ' ')
}
}

verified_kernel_function! {
/// Add a canonical hard break to the last output line, e.g. "a" becomes "a  ".
pub(super) fn with_break(mut line: String) -> String;
ensures(result =>
    result@ == line@ + seq![' ', ' '],
    marked(result@),
);
before { line.push_str("  "); }
proof_after { reveal_strlit("  "); }
after { line }
}

verified_loop_function! {
/// Only zero to three ASCII spaces can fold a tail. Any other byte
/// disqualifies the prefix, so Unicode display width is immaterial.
pub(super) fn folds(prefix: &[u8]) -> bool;
ensures(result => result == foldable(prefix@));
before {
    if prefix.len() >= 4 {
        return false;
    }
    let mut i = 0;
}
while (i < prefix.len()) invariant(
    i <= prefix@.len() < 4,
    forall|j: int| 0 <= j < i ==> prefix@[j] == 32,
) decreases(prefix@.len() - i) {
    if prefix[i] != b' ' {
        return false;
    }
    i += 1;
}
after { true }
}

verified_kernel_function! {
/// Re-read a two-space suffix, including when a third space precedes it.
pub(crate) fn has_break(line: &[u8]) -> bool;
ensures(result => result == space_pair(line@, 32u8));
{
    let n = line.len();
    n >= 2 && line[n - 1] == b' ' && line[n - 2] == b' '
}
}

verified_kernel_function! {
/// Emit the supplied prefix and line, for example "- " and "item".
pub(super) fn prefixed(prefix: &str, body: &str) -> String;
ensures(result => result@ == prefix@ + body@);
{
    let mut line = String::new();
    line.push_str(prefix);
    line.push_str(body);
    line
}
}

verified_kernel_function! {
/// Use the marker only on the first line. A second list line receives
/// the continuation indent even when the marker and indent differ.
pub(super) fn layout_line(first: &str, tail: &str, index: usize, body: &str) -> String;
ensures(result => result@ == (if index == 0 { first@ } else { tail@ }) + body@);
{
    let prefix = if index == 0 { first } else { tail };
    prefixed(prefix, body)
}
}

#[cfg(verus_keep_ghost)]
verus! {
/// A layout oracle can legally break "aaaa # x" after "aaaa".
/// A folding indentation alone cannot exclude a block opener.
proof fn lemma_heading_tail()
    ensures foldable(seq![]),
        crate::spec_classify(seq!['#', ' ', 'x'], crate::canonical_context())
        == crate::production_classify::LineClass::AtxHeading,
{
    let s = seq!['#', ' ', 'x'];
    assert(crate::classify_spec::spec_line_parts(s) == (0int, false));
    assert(!crate::classify_spec::spec_is_markdown_whitespace(s[0]));
    assert(crate::classify_spec::spec_trimmed_range(s, 0) == (0int, 3int));
    assert(crate::classify_spec::spec_marker_run_len(s, 1, 3, '#') == 0);
    assert(crate::classify_spec::spec_atx_heading(s, 0));
}
}

#[cfg(verus_keep_ghost)]
verus! {
/// A measured piece has one canonical content line and the boundary after it.
type Piece = (Seq<char>, bool);

/// The prefix is supplied by the surrounding block parser.
spec fn render(prefix: Seq<char>, piece: Piece) -> Seq<char> {
    let line = prefix + piece.0;
    if piece.1 { line + seq![' ', ' '] } else { line }
}

/// Read the suffix independently of the boundary flag used during emission.
spec fn read(line: Seq<char>, start: int) -> Piece {
    let hard = marked(line);
    let end = if hard { line.len() - 2 } else { line.len() as int };
    (line.subrange(start, end), hard)
}

spec fn clean(piece: Piece) -> bool {
    piece.0.len() > 0 && piece.0.last() != ' '
}

/// Removing the measured prefix and the recognized break recovers the body.
proof fn lemma_line(prefix: Seq<char>, piece: Piece)
    requires clean(piece),
    ensures
        read(render(prefix, piece), prefix.len() as int) == piece,
        render(prefix, piece).take(prefix.len() as int) == prefix,
{
    let line = render(prefix, piece);
    assert(line.take(prefix.len() as int) =~= prefix);
    if !piece.1 {
        assert(line.last() == piece.0.last());
    }
    assert(marked(line) == piece.1);
    assert(read(line, prefix.len() as int).0 =~= piece.0);
}

/// Each hard break delimits a logical segment. Soft wraps rejoin with a
/// single space. No line-width or optimality constraint enters the model.
spec fn segments(lines: Seq<Piece>) -> Seq<Piece>
    decreases lines.len()
{
    if lines.len() == 0 {
        seq![]
    } else {
        let rest = segments(lines.drop_first());
        if lines[0].1 || rest.len() == 0 {
            seq![lines[0]] + rest
        } else {
            seq![(lines[0].0 + seq![' '] + rest[0].0, rest[0].1)] + rest.drop_first()
        }
    }
}

spec fn reparse(first: Seq<char>, tail: Seq<char>, lines: Seq<Piece>) -> Seq<Piece> {
    Seq::new(lines.len(), |i: int| {
        let prefix = if i == 0 { first } else { tail };
        read(render(prefix, lines[i]), prefix.len() as int)
    })
}

/// Given content-preserving layout, every deterministic tokenizer observes
/// the same logical segments (including the ordered hard-break flags).
proof fn lemma_paragraph<T>(
    first: Seq<char>, tail: Seq<char>, lines: Seq<Piece>, source: Seq<Piece>,
    tokenize: spec_fn(Seq<Piece>) -> Seq<T>,
)
    requires
        forall|i: int| 0 <= i < lines.len() ==> clean(lines[i]),
        segments(lines) == source,
    ensures
        reparse(first, tail, lines) == lines,
        segments(reparse(first, tail, lines)) == source,
        tokenize(segments(reparse(first, tail, lines))) == tokenize(source),
{
    let parsed = reparse(first, tail, lines);
    assert forall|i: int| 0 <= i < lines.len() implies parsed[i] == lines[i] by {
        lemma_line(if i == 0 { first } else { tail }, lines[i]);
    }
    assert(parsed =~= lines);
}

/// A code span wider than two columns stays intact before a hard break.
proof fn lemma_long_inline_break() {
    let code = seq!['`', 'a', ' ', 'b', '`'];
    let tail = seq![' ', ' '];
    let lines = seq![(code, true), (seq!['x'], false)];
    assert(code.len() > 2);
    lemma_line(seq!['-', ' '], lines[0]);
    lemma_line(tail, lines[1]);
    let parsed = reparse(seq!['-', ' '], tail, lines);
    assert(parsed[0] == (code, true));
    assert(parsed[1] == (seq!['x'], false));
    reveal_with_fuel(segments, 3);
    assert(segments(parsed).len() == 2);
    assert(segments(parsed)[0] == (code, true));
}
}
