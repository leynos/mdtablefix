# Architecture Decision Record (ADR) 0001: Preserve table structure during reflow

- Status: Accepted
- Date: 2026-04-22

## Context

`mdtablefix` reflows Markdown tables by parsing buffered lines into logical
rows, calculating column widths, and then formatting aligned output. Recent
continuation-row fixes exposed three coupled failure modes:

- Rows with empty leading cells, such as `|   |   | more text |`, lost their
  original column positions during the global row split.
- Rows that contained escaped pipes, such as `\|`, could be reconstructed with
  literal `|` characters and then split into too many cells on the next parse.
- Table widths drifted when ellipsis replacement ran after reflow, because `...`
  and `…` occupy different display widths in the rendered output.
- Table widths also drifted when code-emphasis repair ran after reflow, because
  removing emphasis markers around inline code shortened a cell after its
  column width had already been measured.

These regressions produced malformed tables and markdownlint failures,
including inconsistent column counts and separator widths.

## Decision

The table reflow pipeline now follows these rules:

- Protect leading empty continuation cells with a private marker before
  structural row parsing.
- Preserve physical source-line boundaries, and use the inferred table width
  to recover only complete legacy rows concatenated on one line instead of
  encoding row boundaries as sentinel cell content.
- Restore the protected cells only after parsing has completed.
- Re-escape literal pipe characters in non-leading cells when rebuilding a
  protected row, so reparsing preserves the original cell boundaries.
- Measure column widths with `UnicodeWidthStr::width` and keep separator
  columns at a minimum width of three dashes while preserving alignment markers.
- Apply the enabled table substitutions to buffered table lines before calling
  `reflow_table`, with code-emphasis repair first and ellipsis replacement
  second, so the formatter sees the final cell contents.

## Consequences

- Continuation rows keep their original column positions, even when the first
  cells are empty.
- Escaped pipes remain literal content instead of becoming accidental
  delimiters during reparsing.
- Tables that contain wide Unicode characters or ellipsis substitutions align
  by rendered width rather than byte length.
- Tables containing repaired code-emphasis markers align to the shortened cell
  contents on the first pass.
- Literal cell content cannot be mistaken for an in-band row-boundary marker.
- The parser carries a private marker for leading empty continuation cells and
  re-escapes literal pipes in non-leading cells during row rebuilding, which
  keeps the behaviour deterministic and testable.

## Addendum (2026-09-13)

The accepted decision above is superseded where it describes in-band parser
state. Leading-empty state is now represented during structural parsing by
`Cell { payload: String, leading_empty: bool }`. Escaped pipes are scanned
directly, so `\|` contributes a literal pipe without substituting a payload
character. Parsed cells are converted to strings after structural parsing,
before width calculation and formatting. This removes the U+001D and U+001F
sentinels while preserving the intended table-reflow behaviour.

## Addendum (2026-12-17)

The [canonical table proof](0011-verified-normalization-core.md) establishes
that parsing a rendered table recovers the normalized payloads and alignments,
including U+001D, U+001F, and literal pipes. The
[verification ledger](../verification.md) describes the width contract and the
boundary between this model and production reflow.

The minimum of three dashes in the original decision describes an unaligned
column. Separator cells occupy at least three positions, counting alignment
colons. The minimum spellings are `---`, `:--`, `--:`, and `:-:`.
