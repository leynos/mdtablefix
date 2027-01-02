//! Specify dot-run emission and normalization within a supplied partition.
//!
//! Use `ellipsis_spec::run` as the contract for `emit_run` in
//! `src/ellipsis/kernel.rs`. Check byte widths and fixed points against the
//! same rule. Only `verus/lib.rs` includes this specification module. It is
//! outside the production build.

use vstd::prelude::*;

verus! {

/// Describe the emitted characters for a maximal run of `n` ASCII dots.
///
/// Each complete group of three becomes one ellipsis scalar. A remainder of
/// one or two dots stays literal. For example, `run(5)` is `…..` and `run(6)`
/// is `……`.
pub open spec fn run(n: nat) -> Seq<char> {
    Seq::new(n / 3 + n % 3, |i: int| if i < n / 3 { '…' } else { '.' })
}

/// Return whether the first three characters of `s` are ASCII dots.
///
/// For example, `triple("...x")` is true and `triple("..x.")` is false.
pub open spec fn triple(s: Seq<char>) -> bool {
    s.len() >= 3 && s[0] == '.' && s[1] == '.' && s[2] == '.'
}

/// Normalize every complete ASCII dot triple in one supplied region.
///
/// This function does not join adjacent regions before normalization. For
/// example, normalizing `".."` and `"."` separately leaves both regions
/// unchanged, while normalizing `"..."` emits one ellipsis scalar.
pub open spec fn normalize_runs(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() == 0 { s }
    else if triple(s) { seq!['…'] + normalize_runs(s.skip(3)) }
    else { seq![s[0]] + normalize_runs(s.skip(1)) }
}

proof fn lemma_fixed_point(s: Seq<char>)
    ensures
        normalize_runs(normalize_runs(s)) == normalize_runs(s),
        normalize_runs(s).len() <= s.len(),
        forall|i: int| 0 <= i < 2 && i < normalize_runs(s).len()
            && #[trigger] normalize_runs(s)[i] == '.' ==>
            i < s.len() && s[i] == '.',
    decreases s.len(),
{
    if s.len() == 0 { return; }
    let rest = if triple(s) { s.skip(3) } else { s.skip(1) };
    lemma_fixed_point(rest);
    let output = normalize_runs(s);
    assert(output.skip(1) =~= normalize_runs(rest));
    if triple(output) {
        assert(!triple(s));
        assert(normalize_runs(rest)[0] == '.');
        assert(normalize_runs(rest)[1] == '.');
        assert(false);
    }
    assert(normalize_runs(output) =~= output);
}

/// The match includes all adjacent dots, so the following scalar cannot
/// complete a triple with the run's residual one or two dots.
proof fn lemma_maximal_run(n: nat, tail: Seq<char>)
    requires tail.len() == 0 || tail[0] != '.',
    ensures normalize_runs(Seq::new(n, |_i: int| '.') + tail)
        == run(n) + normalize_runs(tail),
    decreases n,
{
    let s = Seq::new(n, |_i: int| '.') + tail;
    if n >= 3 {
        let smaller = (n - 3) as nat;
        assert(s.skip(3) =~= Seq::new(smaller, |_i: int| '.') + tail);
        lemma_maximal_run(smaller, tail);
        assert(run(n) =~= seq!['…'] + run(smaller));
        assert(normalize_runs(s) =~= run(n) + normalize_runs(tail));
    } else if n > 0 {
        let smaller = (n - 1) as nat;
        assert(!triple(s));
        assert(s.skip(1) =~= Seq::new(smaller, |_i: int| '.') + tail);
        lemma_maximal_run(smaller, tail);
        assert(run(n) =~= seq!['.'] + run(smaller));
        assert(normalize_runs(s) =~= run(n) + normalize_runs(tail));
    } else {
        assert(s =~= tail);
        assert(run(n) + normalize_runs(tail) =~= normalize_runs(tail));
    }
}

/// Keep every scalar other than dots and ellipses explicit. Record each
/// ellipsis as three inert positions, since its UTF-8 width is three bytes.
pub open spec fn skeleton(s: Seq<char>) -> Seq<char>
    decreases s.len(),
{
    if s.len() == 0 { s }
    else if s[0] == '…' { seq!['.', '.', '.'] + skeleton(s.skip(1)) }
    else { seq![s[0]] + skeleton(s.skip(1)) }
}

proof fn lemma_ellipsis_char_is_neutral(s: Seq<char>)
    ensures skeleton(normalize_runs(s)) == skeleton(s),
    decreases s.len(),
{
    if s.len() == 0 { return; }
    let rest = if triple(s) { s.skip(3) } else { s.skip(1) };
    lemma_ellipsis_char_is_neutral(rest);
    let output = normalize_runs(s);
    assert(output.skip(1) =~= normalize_runs(rest));
    if triple(s) {
        reveal_with_fuel(skeleton, 4);
        assert(s.skip(1).skip(1).skip(1) =~= rest);
        assert(skeleton(s) =~= seq!['.', '.', '.'] + skeleton(rest));
    }
}

proof fn lemma_dot_witnesses() {
    reveal_with_fuel(normalize_runs, 6);
    assert(normalize_runs(seq!['a', '.', '.', '.', '.', 'b']) =~= seq!['a', '…', '.', 'b']);
    assert(normalize_runs(seq!['.', '.', '.', '.', '.', '.']) =~= seq!['…', '…']);
    assert(normalize_runs(seq!['.', '.']) =~= seq!['.', '.']);
    assert(run(6) =~= seq!['…', '…']);
    assert(run(5) =~= seq!['…', '.', '.']);
    let mutant = run(5).push('.');
    assert(normalize_runs(mutant) =~= seq!['…', '…']);
    assert(normalize_runs(mutant) != mutant);
}

/// A partition supplied by literal recognition. Each character occupies
/// its UTF-8 byte width, including any supplementary-plane scalar.
pub struct Region {
    pub literal: bool,
    pub text: Seq<char>,
}

/// Count the UTF-8 bytes represented by the characters in `s`.
///
/// This count measures encoded bytes, not terminal or display columns. For
/// example, an ASCII dot contributes one byte and an ellipsis contributes
/// three.
pub open spec fn bytes(s: Seq<char>) -> nat
    decreases s.len(),
{
    if s.len() == 0 { 0 }
    else {
        let c = s[0] as u32;
        let width: nat = if c < 128 { 1 } else if c < 2048 { 2 } else if c < 65536 { 3 } else { 4 };
        width + bytes(s.skip(1))
    }
}

proof fn lemma_same_bytes(s: Seq<char>)
    ensures bytes(normalize_runs(s)) == bytes(s),
    decreases s.len(),
{
    if s.len() == 0 { return; }
    let rest = if triple(s) { s.skip(3) } else { s.skip(1) };
    lemma_same_bytes(rest);
    let output = normalize_runs(s);
    assert(output.skip(1) =~= normalize_runs(rest));
    if triple(s) {
        reveal_with_fuel(bytes, 4);
        assert(s.skip(1).skip(1).skip(1) =~= rest);
        assert(bytes(s) == 3 + bytes(rest));
    }
}

/// A protected position records its entire literal and relative byte offset.
/// Equality thus preserves both boundaries as well as the literal payload.
pub open spec fn protected(parts: Seq<Region>, i: nat) -> Option<(Seq<char>, nat)>
    decreases parts.len(),
{
    if parts.len() == 0 { None }
    else if i < bytes(parts[0].text) {
        if parts[0].literal { Some((parts[0].text, i)) } else { None }
    } else {
        protected(parts.skip(1), (i - bytes(parts[0].text)) as nat)
    }
}

/// Normalize each prose region while preserving the supplied partition.
///
/// Literal regions are copied unchanged. The result retains one output region
/// for each input region and is not rescanned to discover new boundaries. For
/// example, a literal `".."` region next to a prose `"."` region remains two
/// regions and does not become an ellipsis.
pub open spec fn render(parts: Seq<Region>) -> Seq<Region>
    decreases parts.len(),
{
    if parts.len() == 0 { parts }
    else {
        let head = parts[0];
        let text = if head.literal { head.text } else { normalize_runs(head.text) };
        seq![Region { literal: head.literal, text }] + render(parts.skip(1))
    }
}

proof fn lemma_protected_offsets(parts: Seq<Region>, i: nat)
    ensures
        protected(render(parts), i) == protected(parts, i),
        render(render(parts)) == render(parts),
    decreases parts.len(),
{
    if parts.len() == 0 { return; }
    let head = parts[0];
    lemma_same_bytes(head.text);
    lemma_fixed_point(head.text);
    lemma_protected_offsets(parts.skip(1), (i - bytes(head.text)) as nat);
    assert(render(parts).skip(1) =~= render(parts.skip(1)));
    assert(render(render(parts)) =~= render(parts));
}

} // verus!
