//! Container preservation at the output decision of the break pass.
use vstd::prelude::*;
use crate::{canonical_break, spec_classify, ClassifyCtxView};
use crate::production_classify::LineClass;
use crate::classify_spec::*;

verus! {

pub open spec fn prefix_after(prefix: Seq<char>, depth: usize, content: usize) -> Seq<char> {
    if depth == 0 && content == 0 { Seq::empty() } else { prefix }
}

proof fn suffix(s: Seq<char>, i: int)
    requires 0 <= i <= s.len(), forall|k: int| i <= k < s.len() ==> s[k] == '_'
    ensures spec_marker_count(s, i, s.len() as int, '_') == s.len() - i,
            spec_thematic_valid(s, i, s.len() as int, '_')
    decreases s.len() - i
{
    if i < s.len() { suffix(s, i + 1); }
}

proof fn indented_break(n: int, ctx: ClassifyCtxView)
    requires 0 <= n <= 3, !ctx.is_in_fence
    ensures spec_classify(Seq::new(n as nat, |i: int| ' ') + canonical_break(), ctx)
        == LineClass::ThematicBreak
{
    let s = Seq::new(n as nat, |i: int| ' ') + canonical_break();
    assert(s.len() == n + 70);
    assert(forall|i: int| n <= i < s.len() ==> s[i] == '_');
    assert(forall|i: int| 0 <= i < n ==> s[i] == ' ');
    suffix(s, n);
    reveal_with_fuel(spec_indentation_at, 5);
    assert(spec_indentation_at(s, 0, 0, 0) == (n, n)) by {
        if n == 3 {} else if n == 2 {} else if n == 1 {}
    }
    assert(spec_line_parts(s) == (n, false));
    assert(!spec_is_blank_from(s, 0)) by { assert(s[n] == '_'); }
    assert(!spec_is_blank_from(s, n));
    assert(spec_trimmed_range(s, n) == (n, n+70));
    assert(!spec_contains(s, n, n+70, '|'));
    assert(!spec_table_delimiter(s, n));
    assert(!spec_setext_underline(s, n));
    assert(spec_thematic_break(s, n));
}

/// Placement after the native parser has measured a structural prefix.
pub enum Container {
    Root,
    Quote(usize),
    Item(usize, usize),
}

/// The active column is zero when no item is open. Quoted blocks follow
/// place_in_item's separate routing rule.
pub open spec fn spec_container(active: usize, depth: usize, indent: usize) -> Container {
    if depth > 0 { Container::Quote(depth) }
    else if active > 0 && active <= indent { Container::Item(depth, active) }
    else { Container::Root }
}

/// Unquoted item bodies are reclassified after removing the content column.
proof fn lemma_break_keeps_its_container(
    prefix: Seq<char>, active: usize, indent: usize, ctx: ClassifyCtxView,
)
    requires active > 0, active <= indent, indent - active <= 3,
        !ctx.is_in_fence,
    ensures
        prefix_after(prefix, 0, active) + canonical_break() == prefix + canonical_break(),
        spec_container(active, 0, indent) == Container::Item(0, active),
        spec_classify(Seq::new((indent - active) as nat, |i: int| ' ') + canonical_break(), ctx)
            == LineClass::ThematicBreak,
{
    indented_break(indent - active, ctx);
}

/// A root break drops its indentation. A quoted one retains its complete
/// structural prefix, so its body is canonical at the original depth.
proof fn lemma_break_outside_an_item_is_canonical(
    prefix: Seq<char>, active: usize, depth: usize, indent: usize, ctx: ClassifyCtxView,
)
    requires !ctx.is_in_fence, depth > 0 || active == 0 || indent < active
    ensures
        prefix_after(prefix, depth, 0) + canonical_break()
            == (if depth > 0 { prefix } else { Seq::empty() }) + canonical_break(),
        spec_container(active, depth, indent) == spec_container(active, depth, 0),
        spec_classify(canonical_break(), ctx) == LineClass::ThematicBreak,
{
    indented_break(0, ctx);
    assert(Seq::new(0, |i: int| ' ') + canonical_break() =~= canonical_break());
}

/// The second placement keeps the same item, or the same quote, or
/// remains outdented to the root. No incidental indentation is reintroduced.
proof fn lemma_break_fixed_point(
    prefix: Seq<char>, active: usize, depth: usize, indent: usize,
)
    ensures ({
        let content = if depth == 0 && active <= indent { active } else { 0usize };
        let first = prefix_after(prefix, depth, content);
        let next_indent = if content > 0 || depth > 0 { indent } else { 0usize };
        let next_content = if depth == 0 && active <= next_indent { active } else { 0usize };
        spec_container(active, depth, indent) == spec_container(active, depth, next_indent)
            && prefix_after(first, depth, next_content) + canonical_break() == first + canonical_break()
    })
{}

proof fn lemma_item_and_root_examples()
    ensures
        spec_container(3, 0, 3) == Container::Item(0, 3),
        prefix_after(seq![' ', ' ', ' '], 0, 3) == seq![' ', ' ', ' '],
        spec_container(4, 0, 2) == Container::Root,
        prefix_after(seq![' ', ' '], 0, 0) == Seq::<char>::empty(),
{
    lemma_break_keeps_its_container(seq![' ', ' ', ' '], 3, 3, crate::canonical_context());
    lemma_break_outside_an_item_is_canonical(seq![' ', ' '], 4, 0, 2, crate::canonical_context());
}

/// Admission is a parser fact about the retained prefix alone. The probe
/// need not itself be a break and may follow any number of quote markers.
proof fn lemma_quoted_break_classifies(p: Seq<char>, ctx: ClassifyCtxView)
    requires !ctx.is_in_fence,
        spec_line_parts(p.push('x')) == (p.len() as int, false)
    ensures
        spec_line_parts(p + canonical_break()) == (p.len() as int, false),
        spec_classify(p + canonical_break(), ctx) == LineClass::ThematicBreak
{
    let s = p + canonical_break();
    let n = p.len() as int;
    let probe = p.push('x');
    assert(s.len() == n + 70);
    assert(forall|i: int| 0 <= i < n ==> probe[i] == s[i]);
    assert(forall|i: int| n <= i < s.len() ==> s[i] == '_');
    assert(s[n] == '_');
    crate::setext_spec::lemma_line_parts_congruent(probe, s, n);
    suffix(s, n);
    assert(!spec_is_blank_from(s, 0)) by { assert(!spec_is_markdown_whitespace(s[n])); }
    assert(!spec_is_blank_from(s, n));
    assert(spec_trimmed_range(s, n) == (n, n+70));
    assert(!spec_contains(s, n, n+70, '|'));
    assert(!spec_table_delimiter(s, n));
    assert(!spec_setext_underline(s, n));
    assert(spec_thematic_break(s, n));
}
}
