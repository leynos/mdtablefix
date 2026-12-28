//! Setext obligations at the boundary between the scalar scanner and line emission.

use vstd::prelude::*;
use crate::{ClassifyCtxView, canonical_context, spec_classify};
use crate::production_classify::LineClass;
use crate::classify_spec::{spec_line_parts, spec_setext_underline, spec_trimmed_range};

verus! {

/// No preceding context other than an agreeing paragraph can admit an underline.
proof fn lemma_underline_needs_paragraph(line: Seq<char>, ctx: ClassifyCtxView)
    requires spec_classify(line, ctx) == LineClass::SetextUnderline
    ensures ctx.prefix_agrees, ctx.previous == Some(LineClass::ParagraphText)
{
}

/// A source-line offset table gives the half-open output interval of each input.
/// Paragraphs may fold or expand. The adapter obligation for a protected line
/// is that its interval contains one unchanged line. The mask is the exact
/// postcondition of the production mask builder.
proof fn lemma_wrap_keeps_setext_lines(
    source: Seq<Seq<char>>, starts: Seq<bool>, mask: Seq<bool>,
    offsets: Seq<int>, output: Seq<Seq<char>>, t: int,
)
    requires
        starts.len() == source.len(), mask.len() == source.len(),
        offsets.len() == source.len() + 1,
        0 <= t, t + 1 < source.len(), starts[t],
        forall|i: int| 0 <= i < source.len() ==>
            #[trigger] mask[i] == (starts[i] || (i > 0 && starts[i - 1])),
        forall|i: int| 0 <= i < source.len() && #[trigger] mask[i] ==> (
            0 <= offsets[i] < output.len() && offsets[i + 1] == offsets[i] + 1
            && output[offsets[i]] == source[i]
        ),
    ensures
        0 <= offsets[t], offsets[t] + 1 < output.len(),
        output[offsets[t]] == source[t],
        output[offsets[t] + 1] == source[t + 1],
        offsets[t + 2] == offsets[t] + 2,
{
    assert(mask[t]);
    assert(mask[t + 1]);
}

/// The title and the narrow-width continuation both exercise the real grammar.
proof fn lemma_setext_examples()
    ensures
        spec_classify(seq!['A','r','c',' ','G','a','m','b','i','t'], canonical_context())
            == LineClass::ParagraphText,
        spec_classify(seq!['=','=','=','=','=','=','=','=','=','='], paragraph())
            == LineClass::SetextUnderline,
        spec_classify(seq!['=','=','='], paragraph()) == LineClass::SetextUnderline,
        spec_classify(seq!['-','-','-'], canonical_context()) == LineClass::ThematicBreak,
{
    let title = seq!['A','r','c',' ','G','a','m','b','i','t'];
    let underline = seq!['=','=','=','=','=','=','=','=','=','='];
    assert(spec_line_parts(title) == (0int, false));
    assert(spec_trimmed_range(title, 0) == (0int, 10int));
    assert(spec_setext_underline(underline, 0));
    assert(spec_setext_underline(seq!['=','=','='], 0));
    reveal_with_fuel(crate::classify_spec::spec_marker_count, 5);
    reveal_with_fuel(crate::classify_spec::spec_thematic_valid, 5);
}

/// A text line with the same structural prefix precedes the candidate.
spec fn paragraph() -> ClassifyCtxView {
    ClassifyCtxView { previous: Some(LineClass::ParagraphText), prefix_agrees: true, ..canonical_context() }
}

/// The emitted role of a source interval. A break replacement and each
/// reflowed line are tested in the most permissive paragraph context.
/// Verbatim underlines retain their source context because the text above
/// them is copied too. Non-heading verbatim lines require the adapter to
/// establish a non-underline context on reparse.
enum Role {
    Verbatim,
    Paragraph,
    Prefixed,
    Break,
}

/// A classified line carries its actual read-back context.
struct ReadBack {
    text: Seq<char>,
    context: ClassifyCtxView,
}

/// Ordered underline payloads determine the heading levels and their order.
spec fn underlines(lines: Seq<ReadBack>) -> Seq<Seq<char>>
    decreases lines.len()
{
    if lines.len() == 0 {
        Seq::empty()
    } else {
        let line = lines.last();
        let prefix = underlines(lines.drop_last());
        if spec_classify(line.text, line.context) == LineClass::SetextUnderline {
            prefix.push(line.text)
        } else {
            prefix
        }
    }
}

/// A verbatim line consumes one source position. A replacement interval
/// may consume zero or more non-heading positions. The Rust writer must
/// supply these intervals in source order.
spec fn admissible(role: Role, line: ReadBack, consumed: Seq<ReadBack>) -> bool {
    match role {
        Role::Verbatim => consumed == seq![line],
        Role::Paragraph | Role::Prefixed | Role::Break =>
            spec_classify(line.text, paragraph()) != LineClass::SetextUnderline
            && forall|i: int| 0 <= i < consumed.len() ==>
                spec_classify(consumed[i].text, consumed[i].context) != LineClass::SetextUnderline,
    }
}

/// Extending a source prefix by non-underlines cannot change its levels.
proof fn lemma_skip_non_headings(prefix: Seq<ReadBack>, tail: Seq<ReadBack>)
    requires forall|i: int| 0 <= i < tail.len() ==>
        spec_classify(tail[i].text, tail[i].context) != LineClass::SetextUnderline
    ensures underlines(prefix + tail) == underlines(prefix)
    decreases tail.len()
{
    if tail.len() > 0 {
        lemma_skip_non_headings(prefix, tail.drop_last());
        assert((prefix + tail).drop_last() =~= prefix + tail.drop_last());
        assert((prefix + tail).last() == tail[tail.len() - 1]);
    } else {
        assert(prefix + tail =~= prefix);
    }
}

/// Inductive step shared by wrapping and break normalization. Empty prefixes
/// have equal levels by definition. Every admitted emission keeps them equal.
proof fn lemma_emission_keeps_setext_pairs(
    source: Seq<ReadBack>, out: Seq<ReadBack>, consumed: Seq<ReadBack>,
    role: Role, line: ReadBack,
)
    requires underlines(source) == underlines(out), admissible(role, line, consumed)
    ensures underlines(source + consumed) == underlines(out.push(line))
{
    assert(out.push(line).drop_last() =~= out);
    assert(out.push(line).last() == line);
    match role {
        Role::Verbatim => {
            assert((source + consumed).drop_last() =~= source);
            assert((source + consumed).last() == line);
        },
        _ => {
            lemma_skip_non_headings(source, consumed);
            assert(spec_classify(line.text, line.context) != LineClass::SetextUnderline);
        },
    }
}

} // verus!
