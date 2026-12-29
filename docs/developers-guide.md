# Developers guide

## Frontmatter module visibility

The `frontmatter` module is an internal implementation detail of `mdtablefix`.
Its visibility is restricted to `pub(crate)` in the library so the crate does
not expose YAML frontmatter parsing as part of its supported public API.

This boundary matches the role of the module. The helper exists to shield a
leading YAML frontmatter block from Markdown transforms, including library
operations such as list renumbering and the CLI-only thematic-break
normalization. External callers interact with that behaviour through
higher-level formatting entry points rather than by calling the frontmatter
helper directly.

### Rationale

- Keep the public API focused on stable formatting operations rather than
  document pre-processing internals.
- Reduce the risk of accidental API commitments around a narrowly scoped
  helper that may need to change with the processing pipeline.
- Make the intended layering explicit: frontmatter detection supports stream
  processing, but it is not a general-purpose parsing API.

### Canonical frontmatter boundary

[`process_with_frontmatter`](../src/process/mod.rs) is the single authoritative
boundary for splitting and rejoining leading YAML frontmatter. It never passes
the frontmatter prefix to `body_fn`, and it prepends that prefix verbatim to
the closure's output.

Callers must not split, transform, or restore frontmatter outside this
boundary. Both [`process_stream_opts`](../src/process/mod.rs) in the library and
`process_lines` in the package binary route through it. All body transforms
must run inside the closure. The library-owned `renumber_lists` pass runs inside
`process_stream_inner`, controlled by `Options::renumber`; `format_breaks` is
the only CLI-only transform and runs after that pipeline.

The normalization-before-layout order is recorded in
[`ADR 0006`](adrs/0006-single-pass-idempotence.md). Inline footnotes, table
substitutions, list markers, and ellipsis run before the passes that measure
their text, so layout measures final content; only the footnote-definition fold
runs after the wrap, appending lines to the settled block structure.

When working in this area:

- Prefer wiring new behaviour through `process_with_frontmatter` rather than
  exporting frontmatter helpers.
- Treat changes to frontmatter parsing rules as internal architectural changes
  that should update this guide and any affected behaviour documentation.
- Keep the split/rejoin contract and its tests in sync with changes to
  `src/frontmatter.rs`.

## Fetching dependencies before tests

The trybuild suite starts nested `cargo` builds. Cargo resolves dependencies
while it holds the package-cache lock in `$CARGO_HOME`, so a nested `cargo`
that resolves cold can wait on another repository's build for many minutes.

`make test` runs `cargo fetch --locked` first, and `ci.yml` and
`coverage-main.yml` run the same command as an unconditional step before their
test and coverage steps, with no `|| true`. A failed fetch stops the run.
Prepare a direct or offline run with `cargo fetch --locked` first. The estate
lint rule `nested-cargo-offline-tests` checks the fetch steps and the spawn.

## Table reflow architecture

The table reflow pipeline is split into small stages so continuation rows and
separator rows can be handled without losing column structure.

`parse_rows` stores each parsed cell in a private `Cell` value with a payload
and `leading_empty` flag. `split_cells` scans escaped pipes directly, so
neither escaping nor leading-empty state uses an in-band character.
`parse_rows` preserves physical source-line boundaries and delegates
logical-row recovery to `src/reflow/row_parsing.rs`. That module infers the
expected table width, recognizes complete legacy rows concatenated on one
physical line, and retains padded or trailing empty cells as cell data.
`clean_rows` converts the private cells back to payload strings and removes
rows that are entirely empty.

`calculate_widths` measures each column using Unicode display width so the
formatter sizes columns according to the glyphs that will actually be emitted.
`format_rows` applies escaping and padding to each cell, and `insert_separator`
restores the separator row with widths derived from the final table body.

The proof-oriented `table::canonical` module defines a separate, normalized
`Table` value for local render/parse reasoning. It stores payloads and
alignments, so source delimiter widths are intentionally not retained.
`canonical_render` measures each escaped payload as a whole, then derives a
width per column. `canonical_parse` rejects embedded line breaks, splits on
unescaped pipes, removes ASCII layout spaces, and recovers alignment from the
second line. `canonical_repair` handles malformed input separately and is
proved only to return a well-formed table. Keep the scanning, padding, and
proof helpers private to this model and its tests. In
`tests/canonical_tables.rs`, extract contiguous pipe-prefixed runs for paired
document checks and round trips of unpaired table samples. Only the fixture
adapter unfolds adjacent row borders and removes the offset fixture’s escaped
delimiter. Recover continuation rows and convert HTML before checking those
pairs. A delimiter without a header or a single pipe-prefixed line falls
outside the table domain. Production reflow continues to handle continuation
rows through its existing pipeline. See
[ADR 0001](adrs/0001-table-reflow-pipeline.md) and the
[verification ledger](verification.md).

The shared `verified_loop_function!` macro also accepts an optional
`ghost_loop` block for proof-only values captured before each loop-body
iteration. Use it when an invariant needs a snapshot of the pre-iteration
state. It is erased from ordinary Cargo builds. The table kernel reuses the
shared macro and sequence operations, keeping the executable loop body and its
Verus contract together. The compile-pass fixture
`tests/ui/verified_loop_ghost_loop_pass.rs` checks invocation with and without
the optional block.

## Verus verification

The verification harness is maintained by the same contributors who maintain
the formatter. The pinned release in `tools/verus/VERSION` is checked against
the artifact checksums in `tools/verus/SHA256SUMS`;
`tools/rust-prover-tools/REF` pins the `rust-prover-tools` revision that
installs and runs it. The local prerequisites are `uvx` and `rustup`. The
default `PROVER_TOOLS` command uses `uvx` to fetch the pinned runner, while
`VERUS_RUN` selects the runner's Verus execution command. Both variables can be
overridden when diagnosing a local tooling issue or using a prepared
environment.

Run `make verus-install` once to resolve the pinned runner, install the
matching Verus release, Rust toolchain and Z3 solver, and populate the
repository's `.verus` directory. The proof targets install no prover themselves
(`verus run` still ensures the Rust toolchain through `rustup`), and `make`
exports `VERUS_Z3_PATH` (default `.verus/z3/z3`) so Verus finds the solver.
`make verus` then verifies `verus/lib.rs`, the proof entry point for
production-used kernels. `make verus-selftest` runs `verus/smoke.rs`, whose
deliberately false assertion must be rejected; it also fails when the runner
does not reach Verus, so a skipped verifier cannot pass the check.

Each proof mutation has a Makefile target. `make verus-width-mutation` runs
`scripts/check-width-mutation.sh` and requires a strict comparison to fail the
exact-fit contract in the production width module. `make verus-mutation` runs
`scripts/check-classifier-mutation.sh`, which removes the mandatory separator
from the production ATX assembly kernel and confirms Verus rejects the complete
output-classification postcondition. `make verus-fence-mutation` runs
`scripts/check-fence-mutation.sh`, which drops the marker-character comparison
from `closes_fence` and requires the failed obligation to name that function's
contract against `spec_closes`. `make verus-compression-mutation` runs
`scripts/check-compression-mutation.sh`, which makes `delimiter_agendum` ignore
its `compressible` argument and requires the run to fail with that kernel's own
postcondition named. `make verus-emission-mutation` runs
`scripts/check-emission-mutation.sh`, which replaces the `Normalized` arm of
`spec_emission_reads_back` with `true` and requires the block theorem and the
contract's own witness to fail. `make verus-blank-tag-mutation` runs
`scripts/check-blank-tag-mutation.sh`, which deletes the
`spec_blank_tag_raised` disjunct and requires
`lemma_witness_null_specifier_reads_back` to fail — the one obligation that
makes the narrowed hypothesis's satisfiability visible.
`make verus-marker-mutation` runs `scripts/check-marker-mutation.sh`, which is
the one gate that mutates the *specification* rather than production: it drops
the marker-character comparison from `spec_closes` and requires
`lemma_witness_marker_family_holds_the_region` to fail, so the specification's
own marker family is pinned rather than only the production body that realises
it.

The first three mutate one production module, leave every other proof in place,
and demand a named postcondition rather than a bare "did not verify", so a gate
cannot pass on a parse error or an unrelated obligation. The fence,
compression, emission, blank-tag, and marker gates add a stricter rule through
`assert_failures_attributed`: every reported error must be a failed
postcondition located in a named module, the summary line must show the
verifier ran to completion, and every error must carry exactly one source
location, so neither a location-free failure nor a second, unrelated location
can slip past the module check. A coded header such as `error[E0425]:` counts
as an error so that a compiler failure cannot ride along with the intended
rejection, and a `note:` or `warning:` header ends the block it follows, so a
trigger suggestion's location is not read as a second location of the error
above it. Each string that names the clause or witness then has to appear in
the error block that claims it — through `assert_pins_in_block`, or through
`assert_only_pin_block` for the fence and compression gates, whose mutation
must produce exactly one error — so failing a different obligation inside the
right module is not a detection even when the pinned text sits elsewhere in the
transcript. The verifier's summary line is checked separately by
`has_all_pins`, because it belongs to no error block. The two contract gates
are exercised in thirteen shapes by `tests/support/verus_mutation_checks.rs` —
the intended rejection, that rejection followed by a trigger-suggestion note,
an unexpected success, a runner failure, an unrelated module, a
non-postcondition error, an unlocated postcondition error, a coded compiler
error, an error with two source locations, three that fail inside the right
module while omitting exactly one pinned string (the clause or witness name,
the failed postcondition, or the verifier's results line), and one that reports
every pin but not in the block that claims it. Only the first two may succeed.
The fence and compression gates have their own three-shape tables, the third
shape being the wrong-block transcript.

Every gate needs a self-contained proof tree, because it supplies a mutated
copy of a production module and must not touch the working tree. That tree is
built by `scripts/verus-mutation-mirror.sh`, sourced by every gate.
`verus/lib.rs` names its production modules through `#[path]` attributes, so
the builder mirrors the whole `src/` tree and rewrites that one prefix; each
`#[path]` and `include!` inside a production module is already relative to its
own directory and resolves unchanged. Mirroring the tree rather than a list of
kernels is deliberate: a hand-maintained list previously left two gates copying
a stale subset of the module list, and adding the compression planner to
`verus/lib.rs` made those gates die with "couldn't read …/src/fences/plan.rs".
That is an infrastructure failure, not a proof result, and the gates correctly
refused to count it. Adding a production module to `verus/lib.rs` now needs no
change to any gate.

The pull-request workflow runs `make verus`, `make verus-selftest`,
`make verus-mutation`, `make verus-width-mutation`, `make verus-fence-mutation`,
`make verus-compression-mutation`, `make verus-emission-mutation`,
`make verus-blank-tag-mutation`, and `make verus-marker-mutation` on Ubuntu. It
installs Verus and Z3 through the shared `install-prover-tools` action, which
reads the same pins and caches the verified archives, then executes the same
Makefile targets used locally. The [verification ledger](verification.md)
records each claim and its trusted boundary;
[ADR 0011](adrs/0011-verified-normalization-core.md) documents why the proof
scope remains a narrow production-used core.

The `verified_kernel_function!` and `verified_loop_function!` macros live in
`src/verified_kernel_macros.rs`, included by `src/classify_kernel.rs` and by
the fence kernel. They emit one shared executable body for Cargo and Verus,
adding contracts and loop invariants only in the proof build. Their accepted
attributes are limited to documentation, `must_use`, and the verifier's
external-body marker, so macro callers cannot forward a lint-suppressing
attribute. The classifier kernel, its predicate module, and
`src/classify_kernel_consumers.rs` own production structural gates and verified
builders. Use them only in the classifier kernel, its predicate and consumer
modules, and the fence kernel; other callers use the `&str` adapters in
`src/classify.rs`; do not add another scanner or repeat structural matching in
a pass. The classifier-consumer kernels below own those shared decisions. A new
scanner predicate should carry a narrow contract about its characters and
cursor, then be proved from the same body before the top-level classifier
refinement relies on it.

The fence transition kernel in `src/wrap/fence/kernel.rs` follows the same
pattern. `verus/lib.rs` includes it through `#[path]`, and its regex-facing
entry point is `#[cfg(not(verus_keep_ghost))]`, so the proof build sees a
`LineFeatures` value that has already been parsed and never the regex that
produces one. Recognition therefore stays outside the proof, as the
verification ledger records. `FenceTracker` routes each observed line through
`fence_step`, and `compression_changes_region`, the guard `compress_fences`
consults before it rewrites a delimiter, is stated and proved over that same
transition. Callers that hold a whole document rather than a streaming pass use
the public `mdtablefix::wrap::{classify_regions, Region}` re-exports, the batch
counterpart of the tracker. That pair returns one `Region` per input line, in
order: `Delim` where the line opens or closes a fence, `Literal` for the
content a fence holds verbatim, and `Prose` for the ordinary Markdown a pass
may rewrite. `make verus-fence-mutation` is the negative control. It drops the
marker-character comparison from `closes_fence` and requires the failed
obligation to name that function's contract against `spec_closes`, so the fence
proofs are shown to rest on the closing rule they claim to establish.

### Shared classifier consumer kernels

These functions are the verified decision boundary for structural consumers. The
`*_seq` entry points accept Unicode scalar slices plus classifier context;
their production adapters must continue to call the same bodies.

| Kernel                        | Production caller                                   | Contract                                                                                                                                                                                                                                                                                          |
| ----------------------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `classify_seq`                | `classify::classify_line`; all structural consumers | Returns the class and body offset selected by the shared precedence for its line and full context.                                                                                                                                                                                                |
| `wrapping_boundary_seq`       | `wrap::classify_block` and paragraph wrapping       | Returns `AtxHeading`, `ThematicBreak`, or `ListItem` as a wrapping boundary; returns `None` for other classes.                                                                                                                                                                                    |
| `is_table_class`              | `process::buffer::handle_table_line`                | Accepts only `TableDelimiter` and `TableRow`.                                                                                                                                                                                                                                                     |
| `can_be_orphan_specifier_seq` | `fences::attachment`                                | Returns false for `ThematicBreak`, which must stay available to thematic-break preservation.                                                                                                                                                                                                      |
| `is_setext_pair_seq`          | `headings::detect_setext_heading`                   | Accepts only a `ParagraphText` candidate paired with a `SetextUnderline` in its classifier context.                                                                                                                                                                                               |
| `needs_space_after_seq`       | Setext assembly                                     | Reports whether a retained prefix needs a separator after its final scalar.                                                                                                                                                                                                                       |
| `separated_prefix`            | Setext assembly                                     | Retains the prefix and inserts a separator when required.                                                                                                                                                                                                                                         |
| `valid_setext_prefix`         | `headings::detect_setext_heading`                   | Admits indentation and quote prefixes whose paragraph probe begins after the retained prefix.                                                                                                                                                                                                     |
| `convert_setext_seq`          | `headings::convert_setext`                          | Given a valid prefix, level one or two, arbitrary supplied text, and `prefix.len() + text.len() + 4 <= usize::MAX`, constructs the complete heading and proves it is `AtxHeading` in every outside-fence context and not `ParagraphText`.                                                         |
| `convert_accepted_setext_seq` | `headings::convert_setext`                          | Checks candidate and underline roles under their passed contexts plus prefix admission, then returns `Some` exactly when all hold; the value is the exact assembly and is `AtxHeading` in every outside-fence context. Its input capacity bound is `prefix.len() + text.len() + 4 <= usize::MAX`. |
| `is_atx_heading_seq`          | `headings::detect_verified_setext_heading`          | Checks an already assembled line using the classifier; the runtime guard remains in place.                                                                                                                                                                                                        |
| `canonical_break_chars`       | `breaks::canonical_break`                           | Constructs exactly seventy underscore scalars. `lemma_canonical_break_remains_structural` proves that the exact unprefixed output is `ThematicBreak` in every outside-fence context and for every previous class and prefix-agreement value.                                                      |

`lemma_complete_heading_classifies` proves construction for a valid prefix,
either supported level and arbitrary supplied text.
`lemma_setext_prefix_exists` shows the admitted-prefix domain is inhabited with
an empty prefix, three-space indentation, a single quote and a nested quote,
and invokes construction at both levels. The accepted wrapper is on the
production conversion path and proves the class of the exact output it
assembles. Native `String` parsing and the extraction of candidate text from
the source line remain outside this scalar proof boundary; regressions assert
that the expected source text is retained for both levels and all four prefix
shapes. The runtime classifier guard remains a checked-output safeguard. The
canonical-break consumer lemmas also cover every outside-fence classifier
context. Prefix and enclosing-container break preservation remains a separate
domain under [issue #580](https://github.com/leynos/mdtablefix/issues/580).

`validated_setext_prefix_context` owns native prefix and container admission
within the heading parser. It groups prefix agreement, continuation
indentation, permitted prefix characters and code-block indentation checks,
preserving their order and trace events. The detector uses its retained prefix
offset and actual underline context when calling the verified pair gate. This
native parsing helper belongs only to the heading parser and remains covered by
regressions.

The classification compatibility test compares every line under `tests/data`
against an independent regex reference and a checked-in snapshot, carrying
fence, preceding-class and prefix state through each fixture. The reference in
`src/classify_reference_tests.rs` adapts the expressions from revision
`5c3b18e` (the parent of the shared-classifier introduction `01b5a2a`) to the
unified contract. It implements its own prefix and contextual state and shares
only `LineClass` with production; the hashed snapshot is a reviewed regression
oracle, not the independent baseline. Named tests document the deliberate
deltas: stricter ATX separators and six-hash limit; ordered markers limited to
nine ASCII digits and Markdown whitespace; narrower whitespace recognition;
quoted body classification; stricter delimiter cells; contextual Setext
underlines; and tab-prefixed thematic-break text remaining `Literal` and
unchanged by the formatter. Review both the differential result and snapshot
when updating fixtures or classification behaviour.

The reference's private `ReferenceBody` wraps its space/tab-trimmed input.
`reference_block_start` and `is_setext_body` compose within `ReferenceState` in
the documented precedence order. `assert_classification` combines the
independent and production assertions in reference regressions. These helpers
belong solely to the reference test module.

`ListContinuationState` in `src/classify.rs` belongs only to the Setext and
thematic-break consumers. It remembers the content indentation of an active
list marker, then retains it through indented literal and lazy paragraph
continuations, including an indented continuation after a blank line, so an
outdented break cannot be consumed as their underline. It does not reclassify
indented code as paragraph text and is not a general list parser; list
rendering and renumbering retain their own state.

## Internal API reference

`Cargo.toml`:

- The repository is a Cargo workspace containing the root `mdtablefix` package
  and the `test-macros` proc-macro package. It uses resolver 3 so Cargo applies
  the current feature-resolution rules across both packages.
- The shared lint policy enables Clippy's `pedantic` at warning level, denies
  `clippy::missing_docs_in_private_items`, and denies rustc's `missing_docs`.
  Both packages inherit it through `[lints] workspace = true`, so public items
  and private parsing, layout, test-support, and macro-expansion contracts
  remain documented as the workspace grows.

`Makefile`:

- `check-static-regexes`: Runs before Clippy as part of `make lint` and uses
  ripgrep (`rg`) to reject hand-rolled static regular expression declarations.
  The scan lives in `scripts/check-static-regexes.sh` and rejects any `static`
  that wraps `Regex::new` directly in a supported lazy-wrapper constructor —
  `std::sync::LazyLock::new` or `once_cell::sync::Lazy::new`, whether spelled
  directly or fully qualified — so `lazy_regex!` remains the sole sanctioned
  idiom. `tests/static_regex_lint.rs` exercises every supported form.
  Contributors must install ripgrep locally; Continuous Integration (CI)
  installs the pinned version before running the lint gate.
- `lint`: Runs `check-static-regexes` and then the canonical workspace-wide
  command
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`, so
  both workspace packages are checked with warnings denied.

`src/lib.rs`:

- `lazy_regex!`: Declares every static regular expression through a single
  `LazyLock<Regex>` initialization idiom. New static regular expressions must
  use this macro and supply a descriptive expect message that identifies the
  pattern whose compilation failed.

`src/html.rs`:

- `collect_matching`: Performs the canonical pre-order, depth-first DOM
  traversal and clones each matching handle into the supplied output vector.
  `collect_tables` and `collect_rows` delegate their predicates to this helper;
  all new DOM collection must reuse it rather than introduce another recursive
  walker.

`src/textproc.rs`:

- `leading_indent(s: &str) -> &str`: Returns the leading whitespace prefix of
  `s` as a borrowed slice. Whitespace follows `char::is_whitespace`, so Unicode
  whitespace and tabs are included. It returns an empty string when `s` has no
  leading whitespace and returns all of `s` when every character is whitespace.
  External callers may rely on this public helper for that Unicode-prefix
  contract, composing with its borrowed result and calling `to_string()` only
  when storage or an owned return is required. New indent extraction must reuse
  this helper rather than duplicating its logic, except Markdown
  block-indentation checks: `src/wrap/block.rs` owns those checks with its
  crate-private `leading_indent`, which recognizes only spaces and tabs and
  returns both column width and byte offset.

`src/footnotes/mod.rs`:

- `strip_blockquote_markers(s: &str) -> &str`: Returns a borrowed, idempotent
  suffix after removing arbitrary-depth leading `>` markers and their
  interleaved whitespace. New blockquote-prefix code must reuse this helper
  rather than re-deriving the marker-stripping loop.
- `map_footnote_lines`: Copies the input, applies the caller's in-place
  footnote pass, and returns the copy. It is module-private to
  `src/footnotes/mod.rs`; both footnote passes share it so the copy-and-return
  step is written once, and new passes must reuse it rather than open-coding
  the copy.

  ```text
  map_footnote_lines(lines: &[String], apply: impl FnOnce(&mut [String])) -> Vec<String>
  ```

`src/command.rs` command-line surface and formatting:

- `Cli` is the parsed command line and `FormatOpts` the formatting switches it
  carries; `process_lines(lines, opts)` runs the shared pipeline over them.
- `src/command/format_options.rs` holds `FormatOpts` itself, its
  `From<FormatOpts> for Options` conversion, and the two constants its `#[arg]`
  attributes share. The switch declarations and their optional `=<BOOL>`
  grammar are long enough to push `src/command.rs` past the 400-line cap
  `AGENTS.md` sets, so they live beside it; the module is declared only from
  `src/command.rs` and re-exported there, so the split is a line-count boundary
  rather than a new layer. `SWITCH_VALUE` and `HIDE_SWITCH_DEFAULT` are
  `pub(super)` for the same reason: `Cli`'s own `--git`, `--include-untracked`,
  and `--allow-conflicted` switches declare the same grammar and must render
  identically.
- `formatting_closure(opts) -> impl Fn(&SourceDocument<'_>) -> String + Sync`
  builds the one formatter every mode shares. It renders the document's body
  through the pipeline and re-attaches the mark and the selected line ending,
  so standard output, `--check`, `--diff`, and `--in-place` agree byte for byte.
- `format_lines(content, opts) -> Vec<String>` is the pure half of the
  boundary: it splits the body into lines and runs the transforms, leaving the
  terminator to the caller.

`src/driver/run.rs` file-output functions:

- `open_file_parent(path) -> anyhow::Result<(Dir, Utf8PathBuf)>` is the CLI's
  sole ambient filesystem boundary. It opens the selected file's parent
  directory and returns a relative UTF-8 path for capability-scoped handling.
- `analyse_one(mode, path, format)` names the file in any error and delegates
  the work to `driver::analyse` through the capability `open_file_parent`
  returned. `run_stdin`, `run_files` and `execute` are the command boundaries
  built on those pieces.

These moved out of `src/main.rs` when settings resolution took over the
argument parse: `main.rs` now only resolves `Settings`, selects inputs and
hands them to `driver::execute`, so the file-output boundaries live beside the
analysis they call.

`src/io/line_endings.rs` line-ending policy:

- `LineEnding` is the closed set of terminators the formatter can emit;
  `as_str` returns the characters written between lines.
- `detect_line_ending(text) -> LineEnding` counts carriage return and line feed
  (CRLF) pairs, subtracts them from the total line feed count to obtain the
  lone line feeds, and selects CRLF only when it strictly outnumbers them. An
  exact tie, and a document with no line endings at all, select LF, so the
  result is deterministic.
- `count_line_endings(text) -> LineEndingCounts` returns the selection together
  with the `crlf_count` and `lone_lf_count` that decided it.
  `LineEndingCounts::ending` is the selected style, and `detect_line_ending` is
  the selection-only form of the same query, so the command boundaries can
  report the vote without restating the counting rule.
- The counting query is pure and emits nothing. The report lives in the
  boundary that acts on it: a private
  `report_line_endings(counts, operation, path)` in `src/io/replace.rs`, called
  by `rewrite_with` with an `operation` of `"rewrite"` or `"rewrite_no_wrap"`
  and always with the file's path; and, because the binary is a separate crate
  and cannot reach that private helper,
  `driver::report_line_endings(counts, operation, path)` in
  `src/driver/mod.rs`, called by `driver::analyse` with `"file"` and the
  display path — the path the user wrote, not the bare name the capability
  reads by — and by `format_stdin` with `"stdin"` and `None`, which the report
  renders as `<stdin>`. The message shape is identical across boundaries, so
  one filter finds them all.
- `serialize_lines(lines, ending) -> String` joins lines with the selected
  terminator and appends one further terminator, yielding an empty string for
  no lines.
- `detect_line_ending` is a pure query and emits no events. The rewrite
  helpers report the selected ending at `debug` level, with the `crlf_count`,
  `lone_lf_count`, and `selected_ending` fields, and also name the entry point
  and the file, so the decision is traceable without the query becoming
  side-effecting.

Detection runs on the raw document at each input boundary: `rewrite_with` in
`src/io/replace.rs`, `driver::analyse` in `src/driver/mod.rs`, and
`format_stdin` in `src/driver/run.rs`, each reporting through its own
`report_line_endings` with the same message shape. The internal pipeline stays
LF-only — `str::lines` strips each line's terminator before a transform sees it
— and only the serializer re-applies the detected style. Standard input keeps
its historical contract of printing one terminator even when it produces no
lines, which `tests/parallel.rs` pins.

The mode selects behaviour rather than a formatting variant: every mode shares
the one closure `formatting_closure` builds, and `driver::analyse` chooses what
to do with its result, so standard output and `--in-place` cannot disagree
about the formatted text. New file-output call sites must receive a directory
capability and relative `camino::Utf8Path` rather than performing ambient
filesystem access themselves.

`src/io/replace.rs`:

- `replace_file(directory, path, contents) -> std::io::Result<()>` performs the
  shared atomic replacement. It declines a symlinked target and creates a
  `create_new` temporary file in the same directory. On Unix, creation requests
  mode `0600`, so the caller's umask cannot grant group or other access. It
  writes, flushes and syncs the contents, then applies the target's permissions
  through the open file handle before calling `swap_into_place` in
  `src/io/swap/mod.rs`. On Windows, creation uses the containing directory's
  inherited security descriptor, and the swap clears a destination's read-only
  attribute first because that attribute blocks the rename. It attempts to
  remove the temporary file when a later step fails. Both entry points call the
  one implementation, and the CLI and `rewrite`/`rewrite_no_wrap` reach it
  through `replace_file_if_unchanged`.
- `replace_file_if_unchanged(directory, path, expected, contents) -> std::io::Result<bool>`
  writes exactly as `replace_file` does, except that it reads the target back
  and compares it against `expected` twice: once after the temporary file is
  written and synced, and once after the destination is prepared and
  immediately before the rename. It returns `Ok(false)` when the target no
  longer held `expected`: the target is left exactly as it is and the temporary
  file is removed, and the caller decides what a target that moved on means for
  its run. A target that cannot be read back at all is an `Err`: a caller that
  asked a conditional question must not be told the condition failed when the
  question could not be put. It is not a true compare-and-swap — no supported
  platform's rename compares contents — but every window before the rename, the
  whole formatting run, is closed.
- `open_parent(path) -> std::io::Result<(Dir, Utf8PathBuf)>` is the library's
  only ambient filesystem boundary. It opens a directory capability for the
  target's parent and returns the target's file name relative to that
  capability.
- `remove_failed_temporary_file(directory, temp_path)` is the `pub(super)`
  helper `replace_inner` calls after any `write_and_swap` failure — a write,
  flush or sync failure, or a failure inside the swap itself, not only a failed
  rename — to remove the leftover temporary file via `remove_temporary_file`.
  Best effort: it traces a removal that succeeds (`trace!`); a removal that
  fails is logged at `debug` level and increments
  `mdtablefix_io_temporary_cleanup_failures_total`, and is not returned, so the
  caller still sees the original replacement failure; the `#[cfg(test)]`
  re-export in `src/io/mod.rs` lets `src/io_metrics_failure_tests.rs` drive it
  directly.

`src/reflow/mod.rs`:

- `Cell`: Carries a parsed cell payload and leading-empty state until the parse
  stage completes.
- `parse_rows`: Parses trimmed table lines into `Cell` rows while preserving
  continuation-row boundaries.
- `clean_rows`: Converts `Cell` rows to payload strings and drops rows that
  contain no cell content.
- `calculate_widths`: Computes the emitted display width required for each
  output column.
- `format_rows`: Escapes literal pipes, pads cells to the computed widths, and
  emits aligned table lines.
- `insert_separator`: Reinserts a formatted separator row after the header when
  one was parsed or promoted.
- `detect_separator`: Chooses the separator source, preferring an explicit
  separator line and otherwise promoting the second parsed row when valid.

`src/reflow/row_parsing.rs`:

- `cell_is_semantically_empty(&Cell)`: Treats a payload-empty cell or a
  leading-empty cell as empty parser content.
- `split_physical_rows`: Recovers complete logical rows from each physical row
  using the inferred width, without treating padded cell delimiters as row
  boundaries.
- `infer_expected_width`: Derives the logical column count from the first row
  and complete legacy concatenations, including embedded separator rows.

`src/table/mod.rs`:

- `format_separator_cells`: Expands separator cells to the target widths while
  preserving Markdown alignment markers.

`src/process/buffer/mod.rs`:

- `TableSubstitutions`: Carries only the `ellipsis` and `code_emphasis` flags
  that must be applied before table reflow. The process module passes this
  private subset to `ProcessBuffer::new`, keeping unrelated `Options` flags out
  of the buffer's interface.
- `ProcessBuffer::new(&TableSubstitutions)`: Creates the stream-processing
  buffer and records the substitutions that `flush` applies to table lines. For
  a table run, `flush` applies code-emphasis repair first, then ellipsis
  replacement, and only then calls `reflow_table`, so width measurement sees
  the final cell text in a deterministic order. The non-table branch emits
  buffered lines unchanged; the parent pipeline retains the existing
  post-processing path for those lines.
- `ProcessBuffer::finish(self) -> (Vec<String>, Vec<bool>)`: Consumes the
  buffer, flushes any pending table, and returns output lines with table
  markers. `process_stream_inner` uses it at end of input; callers must not
  issue a separate final `flush`.
- `ProcessBuffer`: Owns the stream-processing output buffer, the pending table
  run, and the table-mode state for `process_stream_inner`. The parent process
  module is responsible for orchestration; the buffer owns the boundary rules
  that decide when fence lines pass through verbatim, when a pipe-led row
  starts table mode, and when a new Markdown block flushes a pending table
  before the block line is processed. Debug instrumentation in this module must
  not log raw Markdown lines; use bounded fields such as line lengths and
  buffer counts.

`src/footnotes/renumber/definitions/mod.rs`:

- `collect_definition_updates`: Scans lines for footnote definitions and
  promotable numeric-list candidates, assigns sequential numbers, and rewrites
  inline references within definition bodies to produce the definition rewrite
  plan.
- `definition_segment_end`: Returns the exclusive end row of a definition
  segment, absorbing continuation and connector-blank lines up to the block
  end. The sibling `reorder` module shares this boundary primitive so scanning
  and reordering compute definition boundaries identically.

`src/footnotes/renumber/reorder/mod.rs`:

- `reorder_definition_block`: Reorders the final footnote-definition block
  according to the numbering plan built by the sibling `definitions` module. It
  keeps continuation lines attached to their definition, preserves block
  prefixes, migrates leading separator blanks at the first segment boundary,
  and skips mutation with a warning if the composed block would change row
  count.

The `reorder` module was extracted from `definitions` during the module-size
refactoring audit covering issues `#357`–`#367` in PR `#368`.

`src/wrap/tokenize/scanning.rs`:

- `scan_code_suffix_end(text: &str, start: usize) -> usize` advances `start`
  past any recognized inflectional or possessive suffix that is directly
  attached to a closing inline-code fence at that position. Recognized shapes
  are: a hyphenated compound where the word after the hyphen starts with a
  lowercase letter (e.g. `-style`), a possessive `'s`, and bare alphabetic
  suffixes (`s`, `ed`, `ing`, and any other run of ASCII letters). Returns the
  original `start` when no suffix is recognized.

`src/wrap/inline/fragment.rs`:

- `has_inline_code_structure(text: &str) -> bool` returns `true` when `text`
  begins with a backtick fence (optionally preceded by an opening bracket or
  punctuation) and contains a corresponding closing fence, with or without a
  trailing inflectional suffix. Used by `classify_fragment` and
  `src/wrap/inline/span_grouping.rs` to identify combined code+suffix tokens as
  atomic inline code.

## CLI driver and reporting architecture

### Read-only by type

`ReadOnlyDir` in `src/driver/mod.rs` is a newtype over `cap_std::fs_utf8::Dir`.
It exposes only `new` and `read`, so the reporting modes receive a capability
that cannot write: read-only access is a property of the type rather than of a
convention or of a test double that declines to write.

Re-use policy:

- `driver::analyse` clones the caller's writable `Dir` capability with
  `try_clone` and wraps the clone as a `ReadOnlyDir`, so every mode reads
  through one type and only `Mode::InPlace` holds a capability that can write.
  The clone is how the same directory handle serves both the read and the write.
- Keep the read-only view on the type system. A convention can be broken by a
  later edit that never read the convention, and a runtime flag records a
  decision that a wrong branch can still make; a type with no write method
  cannot. A test double proves only that the double declined, not that the
  production path cannot write.

### One formatter, built once

`Formatter` in `src/driver/mod.rs` is:

```rust
pub type Formatter = dyn Fn(&SourceDocument<'_>) -> String + Sync;
```

`formatting_closure(opts)` in `src/command.rs` builds the closure once per run,
and `run_files` passes it by reference to every file and every mode. `assess`
is the only place it is called. A mode that built its own formatting path is
the defect this design exists to prevent.

One closure behind both reporting modes and the writer is what makes `--check`
and `--in-place` structurally unable to disagree: they assess the same bytes
with the same formatter, so neither can report drift the other would not write,
or leave a file the other reported. A mode with a second formatting route would
drift from the writer by edits rather than by construction, which is the
divergence the shared closure removes. See
`docs/adrs/0009-check-and-diff-reporting.md`.

The structure is necessary but not sufficient, and it is tested as well as
argued. `tests/check_prediction.rs` runs the reporting and writing modes over
byte-identical copies of one document and compares the report against the
writer's bytes. Those two runs alone would be vacuous, because both modes
consult one shared change decision: a decision that answered wrongly would move
them together and the comparison would still agree. Each case therefore runs
the document a third time in print mode, which renders the formatter's output
without consulting that decision, and measures both sides against it. Its
sixteen-document corpus is in `tests/check_prediction/corpus.rs`, one document
per transform flag, each measured to drift under the flag it is paired with.

### Explicit argument order

`driver::in_argument_order(Vec<(usize, T)>) -> Vec<T>` sorts indexed results by
their recorded index. `rayon`'s `ParallelIterator::collect` into a `Vec` is not
documented to preserve input order, so a report list that relied on it could
follow completion order instead of argument order, and the difference would be
invisible on a machine that happened to finish in order. The index is captured
by `par_iter().enumerate()` in `src/driver/run.rs`'s `run_files`, and
`in_argument_order` restores the sequence explicitly. Because each index is
unique, sorting on it is deterministic whatever order the workers produced.

`tests/cli_check/ordering.rs`'s `reports_every_file_in_order` pins the
sequence: its batch of eight files is in neither alphabetical nor size order,
so a report list that came back sorted by file name, by file size, or by
completion order is rejected rather than passing by luck. The plan records the
reasoning as `AX-4`.

## The binary's private driver

`src/driver/mod.rs` is declared `mod driver;` in `src/main.rs`, so it is not
part of the published library. The library's formatting entry points return
values, not `Result`s, and its public filesystem entry points (`rewrite`,
`rewrite_no_wrap`, `replace_file`, and `replace_file_if_unchanged`) return
`std::io::Result`, so they are fallible and independent of the CLI's filesystem
policy and exit-status handling. The CLI's directory capabilities, and its
`Mode`, `Inputs`, and `ExitStatus` types, live in the binary.

This placement is why the module can hold `anyhow` error types: its callers are
the binary's own, so the module fails with context-rich errors and reports them
at the command boundary. The public library keeps the formatting entry points
and the report types (`mdtablefix::report` is public so a host can render a
`FileReport` itself) and returns `std::io::Result` from its filesystem entry
points rather than the binary's diagnostic error type.

The unit tests live in three modules beside it: `src/driver_contract_tests.rs`
covers the exit-status contract, `Inputs::resolve`, and `in_argument_order`;
`src/driver_report_tests.rs` covers the assessment and both reporting renders;
and `src/driver_in_place_tests.rs` covers the write-back. Their fixtures — the
two tables, the identity and aligning formatters, and the capability-scoped
temporary directory — are shared through `src/driver_test_support.rs`. The same
contract is exercised end to end through the built binary by
`tests/cli_check.rs`, `tests/cli_diff.rs`, and the BDD scenarios in
`tests/features/`.

### Fallible shared driver-test helpers

The private helpers in `src/driver_test_support.rs` return `anyhow::Result`
values with filesystem context:

- `fixture(name: &str, content: &str) -> anyhow::Result<(TempDir, Dir)>`
  creates a temporary directory and opens its `Dir` capability, creates any
  parent directory named by `name`, and writes the fixture file. It reports a
  non-UTF-8 temporary path. It adds context to directory creation, capability
  opening, parent creation, and fixture-writing errors. Keep the returned
  `TempDir` alive while using `Dir`; dropping it removes the directory.
- `read(directory: &Dir, name: &str) -> anyhow::Result<String>` reads through
  the capability and adds the fixture name to read errors.
- `readable(directory: &Dir) -> anyhow::Result<ReadOnlyDir>` clones the
  capability and adds context if cloning fails.

Tests that call these helpers return `Result<()>` and propagate helper errors
with `?`. Fallible `rstest` fixtures are injected as `Result<T>` parameters,
using `#[from(fixture_name)]` where specified, then propagated with `?` in the
test body. This keeps fixture errors visible in the test result and retains each
`TempDir` for the test's lifetime.

### File selection is a second private tree

`--git` adds two more modules to the binary and no library surface.
`src/command.rs` holds the clap surface, including the `ArgGroup`s and the
post-parse check that the four git-only flags arrive with `--git`.
`src/git_inputs.rs` is the composition root: it turns the command line into a
selection question and the answer back into the paths `run_files` receives, and
it is the one module that knows the whole selection tree at once.
`src/select/mod.rs` and its submodules state and answer that question.

```plaintext
src/select/mod.rs               the tree root: module list and dependency rule
src/select/policy.rs        select_files, FileIdentity, PathKind, PathProbe, ProbeFailure
src/select/extensions.rs    --md-exts parsing and matching
src/select/fs_probe.rs      AmbientPathProbe, the working-tree adapter
src/select/git_ls_files.rs  the git subprocess and its framing
src/select/git_failure.rs   Git failure types, diagnostics, and categories
src/select/git_output.rs    NUL-delimited output parsing and diagnostic scrubbing
src/select/conflict.rs      filesystem-independent marker policy and refusal
                            decision
src/select/repository_state.rs  Git operation-state probing and ConflictGuard
```

Dependencies point inwards, in one direction only. `policy` names the
`PathProbe` port and imports neither `std::fs`, `std::process`, nor `cap_std`,
so the rule it states can be read and tested without a filesystem; the adapters
and the composition root depend on the policy, never the reverse. Nothing in
the tree holds a directory capability: the paths it returns are relative to the
working directory, and `main` opens each file's parent as it does for a path
the user typed, so a `--git` run reaches the same capability-scoped writer as
every other run.

The selection is tested at three levels. The sibling `*_tests.rs` files beside
each module cover the policy and its adapters as unit tests, and the boundary
tests in `src/select/git_ls_files_git_tests.rs` run the real `git`, because the
framing the adapter depends on — NUL-terminated, unquoted, verbatim paths
relative to the process working directory — is exactly the part a fake would
assume. Its sibling, `src/select/git_ls_files_tests.rs`, covers the adapter's
environment discipline and how Git's output is read, spawning no process. The
scenarios in `tests/features/git_file_selection.feature`, bound by
`tests/git_file_selection.rs` to the steps in `tests/steps/git_selection.rs`,
build real repositories and drive the built binary as a user would.
`tests/cli_git.rs` covers what a scenario cannot state as behaviour: the
grammar of the flags, the `--help` rendering, and the properties a reader of a
terminal depends on.

The Git scenario fixture keeps its snapshot traversal private to
`tests/steps/git_selection/fixture.rs`. `snapshot` is the only entry point for
the steps: `walk_snapshot` visits directories, and `record_snapshot_entry`
records each file or link and recurses through that walker. These helpers are
specific to the Git fixture's byte comparison and must not be reused by other
test suites.

Both fixture sets neutralize the ambient Git configuration
(`GIT_CONFIG_NOSYSTEM`, `GIT_CONFIG_GLOBAL`, and `HOME`), so the developer's own
`core.excludesFile` cannot change what is selected, and they supply the
identity that `GIT_CONFIG_GLOBAL=/dev/null` would otherwise remove. No
assertion quotes Git's own wording: this tool's text is the part under test,
and Git's is relayed beside it rather than folded into it.

## HTML parser dependency coupling

HTML table conversion uses `html5ever` for parsing and `markup5ever_rcdom` for
the temporary DOM sink. These crates must stay on the same `markup5ever` parser
stack because `RcDom` implements the `TreeSink` trait from that shared
dependency line. If `html5ever` is upgraded, update `markup5ever_rcdom` in the
same change and run the compile-time parser integration test before merging.

The manifest uses caret requirements rather than exact pins, so compatible
patch updates remain available. The lockfile records the concrete crate release
selected for the branch.

## Fence normalization module

`src/fences/mod.rs` exposes the preprocessing helpers used by the `--fences`
option.

- `compress_fences(lines: &[String]) -> Vec<String>` performs
  `FenceTracker`-driven conditional rewriting. For each matched fenced block,
  it determines whether normalizing the outer delimiter would make an inner
  fence line structural. This covers same-marker inner fences and the
  cross-marker case where an inner backtick fence would become structural after
  an outer tilde fence is converted to backticks. If so, it preserves the
  original outer delimiter width and marker family. Matched fenced blocks
  rewrite both delimiters; a block the document ends inside (no matching
  closing delimiter, including a closer in the other marker family) rewrites
  only the opening delimiter and emits every interior line verbatim. The
  preserved-delimiter rule above applies to both, so an unclosed block whose
  interior holds a fence-shaped line also keeps its original outer delimiter
  width and marker family. Lines that are not fence delimiters at all are still
  emitted with their stateless compressed rewrite, which is a no-op for
  non-fence lines.
- `attach_orphan_specifiers(lines: &[String]) -> Vec<String>` attaches a lone
  language identifier line to the following unlabelled fence, but only when the
  scanner is outside any active fenced block. It uses `FenceTracker` to skip
  attachment for specifier-like lines and target fences that appear inside an
  open block, including nested cases preserved by `compress_fences`.

Both functions reuse `FenceTracker` from
[src/wrap/fence.rs](../src/wrap/fence.rs) for structural fence detection. This
keeps preprocessing semantics consistent with the wrapping pipeline. See
[docs/architecture.md](architecture.md) for the processing pipeline context.

## Documenting private state-machine helpers

Private helpers that maintain invariants over shared mutable state, such as
`ProcessBuffer`'s flush predicates and the continuation span helpers, document
the invariant they preserve, the guard ordering that preserves it, and the edge
case that justifies the helper. They do not carry `# Examples` sections, which
is the exception to the examples rule in `AGENTS.md`. Their contracts are
transitions over private state that cannot be constructed or observed outside
the module, so an example would be either untested prose or a misleading
reconstruction of the caller's state machine. Unit tests are the executable
specification for these helpers; the doc comment explains why the behaviour is
required, not how to call it.

## Design decisions

The rationale for the staged table reflow pipeline is recorded in
`docs/adrs/0001-table-reflow-pipeline.md`. Refer to that ADR when changing the
parse, width-calculation, or separator-handling flow so implementation changes
stay aligned with the documented design constraints.

The rationale for treating date-like prose sequences as atomic inline fragments
is recorded in `docs/adrs/0003-date-sequences-as-inline-fragments.md`. Refer to
that ADR before adding new date forms or changing the span-grouping boundary.

## Wrap module architecture

The wrapping pipeline for `--wrap` is:

`wrap_text` parses each leading blockquote with `BlockquotePrefix` before any
block classification. The abstraction exposes the source prefix, nesting depth,
and stripped inner content: downstream classification and prefix-aware wrapping
receive the inner content, while emitted lines retain the source prefix.
`FenceTracker` receives the same inner content and depth. An open fence closes
when a compatible marker is observed at its opening depth, or implicitly when
the current depth drops below that opening depth (the `depth < open_depth`
contract). A transition from depth 3 to depth 2 therefore retains a fence
opened at depth 2; it closes only once the depth falls below 2. Processing
stages that loop over raw Markdown use the crate-private `observe_source_line`
helper. It parses `BlockquotePrefix` once and returns the fence state before
observation, whether the line is a fence marker, and the resulting state. The
public `observe_line` and `in_fence_for_line` compatibility helpers remain for
callers that need one of those individual operations; they apply the same
depth-aware tracking.

1. **Block classification.** `classify_block` in `src/wrap/block.rs` inspects
   each stripped inner line and decides whether it should pass through verbatim
   or enter the paragraph wrapper. `wrap_text` injects a shared
   [`LinkReferenceMatcher`] into each call. Fenced code blocks, indented code
   blocks, headings, tables, directives, thematic breaks, link reference
   definitions, and blank lines stop paragraph accumulation.

   `classify_residual_block` in the same module owns only blockquote, footnote,
   link-reference, and markdownlint recognition. Wrapping calls it after the
   shared line classifier; Setext conversion calls it after its candidate has
   been classified as paragraph text. Callers must not use it in place of the
   shared classifier for headings, lists, thematic breaks, or tables. This
   keeps the regex and link-matcher boundary separate from the character
   scanner's structural decision.

   Before the loop, `wrap_text` calls `headings::setext_heading_lines`, which
   marks both lines of every valid Setext pair, and emits a marked line
   verbatim through `ParagraphWriter::push_verbatim`, so the underline is never
   joined to its text or to the paragraph below it; see
   [issue 562](https://github.com/leynos/mdtablefix/issues/562). The helper is
   crate-private and derives its marks from `setext_text_lines`, so it applies
   exactly the candidate rules `--headings` conversion applies (fence-aware,
   refusing block starts, table syntax and indented code) and never classifies
   a line on its own. Its only caller is `wrap_text`; `format_breaks` takes its
   Setext decision from the shared line classifier instead, and new callers
   should prefer that classifier over adding a third route.

2. **Prefix-aware paragraph handling.** `ParagraphWriter` in
   `src/wrap/paragraph/mod.rs` is the single entry point for prefix-aware
   wrapping. `wrap_with_prefix` computes the available content width once from
   the Unicode display width of the first-line prefix, then feeds the paragraph
   text into `wrap_preserving_code`. `ParagraphState` owns the ordinary
   paragraph segments, their shared indentation, any remembered continuation
   indentation, and an optional deferred `PendingPrefix`.

   **Pending prefix deferral.** When `handle_prefix_line` processes a line
   whose text contains an unclosed inline code span (checked by
   `has_unclosed_code_span`), it clears the current paragraph buffer and saves
   the prefix, rest text, available width, `repeat_prefix`, and `hard_break`
   flag into `ParagraphState::pending_prefix` as a `PendingPrefix` value rather
   than wrapping immediately. `PendingPrefix` also records original source
   lines for ambiguity-preserving passthrough, and `synthetic_join_spaces`
   stores byte offsets for spaces inserted by continuation joining so only
   formatter-created code-span edge spaces are trimmed later. Subsequent source
   lines are routed via `handle_pending_continuation` (in
   `src/wrap/pending.rs`) instead of the normal wrapping path.
   `handle_pending_continuation` classifies the line and delegates each
   soft-wrapped continuation chunk to `apply_continuation_chunk` in
   `src/wrap/continuation.rs`, the module that owns the join/update/dispatch
   state machine. Each continuation is joined onto `pending_prefix.rest` via
   `join_pending_continuation`, which inserts a space unless the continuation
   begins with the exact matching closing fence (detected by
   `continuation_begins_with_closing_fence`). Blockquote continuations are only
   joined when their prefix exactly matches the pending prefix. After joining,
   `apply_continuation_chunk` consults `update_span_state` to drive a
   `SpanStateUpdate` (`StillOpen`, `ClosedAndReopened`, or `Flush`); when the
   same chunk both closes the pre-existing span and opens a new one, the helper
   emits the closed prefix segment and keeps the new span pending rather than
   inventing a closing fence. `ParagraphState::drain_pending_prefix` takes that
   pending segment and clears the regular paragraph buffers before final
   emission. `PendingPrefix::used_prefix` tracks whether the original prefix
   has already been emitted, and `pending_prefix_for_next_segment` uses it to
   give the first split segment the original prefix and later split segments
   the continuation indent. `TailReflow` records whether prose after a resolved
   span may remain buffered for greedy reflow or must flush after an ambiguous
   close-and-reopen transition. If the opener is at or near the end of its
   source line, `PendingPrefix` marks subsequent continuations as verbatim, so
   joining does not create leading or trailing spaces inside the code span.
   When the projected join would exceed the available content width, the
   pending line and continuation retain conforming authored boundaries inside
   that span rather than forming a Markdownlint-invalid overlong line.
   Otherwise, `flush_paragraph` passes resolved content through the ordinary
   wrapper so prose after the span is reflowed in the same pass. The exception
   is `ContinuationMode::VerbatimFlush`: when the scanner sees a closing fence
   immediately followed by a word character, `flush_paragraph` emits
   `pending.original_lines` verbatim instead of rewrapping the buffer. When
   `hard_break` is set, two trailing spaces are appended to the last emitted
   line. `clear()` on `ParagraphState` also resets `pending_prefix` to `None`.

   `ContinuationMode` records how pending continuations are handled:
   `Normalize` uses ordinary Markdown soft-break spacing, `TightCodeSpan`
   suppresses synthetic spaces after an opener at end-of-line, and
   `VerbatimFlush` preserves `pending.original_lines` for ambiguous close and
   reopen sequences. The `code_span_trim` module contains
   `trim_code_span_edge_spaces`, which matches code spans by exact fence length
   and removes only spaces whose byte offsets appear in
   `synthetic_join_spaces`. The `spanning_code` module handles ordinary
   paragraphs whose code span crosses a source boundary: when the joined span
   is overlong but every source line conforms, it retains only boundaries
   inside that span, restores the paragraph indentation, and leaves surrounding
   prose to the greedy wrapper. Its private
   `has_potential_synthetic_edge_space` prefilter is owned and called only by
   `code_span_trim`; the private `overlong_span_crossing_boundaries` helper,
   which qualifies and splits candidates, is owned and called only by
   `spanning_code`. Paragraph-level composition uses the existing `pub(super)`
   functions, without exposing either helper across modules. The private
   `join_if_fits` and `reattach_prose` helpers, plus the `ProseEdge` enum, are
   owned by `spanning_code`. `preserve_span_boundaries` is their only
   production call-site: `reattach_prose` composes width-checked joining with
   the greedy wrapper while retaining each edge's join order, trim direction,
   and placement. Do not reuse it for ordinary paragraph wrapping. Trace events
   record width-triggered preservation, prefix-mismatch flushes, and
   `TailReflow` transitions at these non-obvious decision boundaries.

3. **Fragment construction and line fitting.** `wrap_preserving_code` in
   `src/wrap/wiring.rs` builds the `TracingObserver` adapter and delegates to
   `wrap_preserving_code_observed` in `src/wrap/inline/wrapping.rs`, which
   tokenizes prose with `tokenize::segment_inline_observed`, groups the tokens
   into `InlineFragment` values via `determine_token_span_observed` in
   `src/wrap/inline/span_grouping.rs`, and calls
   `textwrap::wrap_algorithms::wrap_first_fit` over the accumulated fragment
   buffer. The unsuffixed `segment_inline` and `determine_token_span` are
   `#[cfg(test)]`-only wrappers that call their `_observed` counterparts with
   no observer; they do not exist in a production build, and are kept only
   because they keep test call sites readable. Token predicates in
   `src/wrap/inline/predicates.rs` classify punctuation, links, code spans, and
   footnote markers. Span grouping helpers in `src/wrap/inline/span_helpers.rs`
   extend grouped spans over trailing punctuation, couple adjacent footnote
   references, and merge chained inline code or link tokens.
   `determine_token_span_observed` starts from `initial_token_span`, which
   forward-couples opening punctuation tokens (`(`, `[`, and CJK openers) to
   the next inline code span or Markdown link so wrapping never leaves a lone
   opener at the end of a line, and couples any unspaced token to a following
   inline code span so a later join cannot turn the break into a space.
   `try_couple_inline_link_after_opener` applies the same rule to parenthesized
   inline citation links such as `([1](url))`, grouping the opener and link as
   one `SpanKind::Link` so adjacent citations like `([1](url))([2](url2))` do
   not split at the boundary. `looks_like_bracketed_reference` recognizes the
   tokenizer's split closing half `1]` as well as the merged `[1]`; only ASCII
   digits qualify, so the predicate stays disjoint from `looks_like_link` and
   `looks_like_footnote_ref`. `try_couple_bracketed_reference` couples an
   opening bracket to its reference and absorbs trailing punctuation.
   `SpanKind::BracketedRef` and `FragmentKind::BracketedRef` keep the merged
   span atomic during fitting and post-processing, so the opening bracket
   cannot be stranded at a line end. At the tokenizer level,
   `segment_inline_observed` also stops trailing-punctuation and plain-text
   scans at an unescaped `([` boundary via `scan_trailing_punctuation_end` and
   `scan_plain_text_end`, both using `starts_inline_citation`, so the citation
   opener `(` is emitted as its own token instead of being swallowed into the
   preceding token's punctuation cluster. That boundary gives
   `determine_token_span_observed` and `try_couple_inline_link_after_opener` a
   clean opener token to couple with the following inline link, making the full
   `([n](url))` span atomic, while escaped sequences such as `\([` bypass the
   early exit and remain plain text. `normalize_footnote_ref_spacing` in
   `src/wrap/inline/normalize.rs` then removes whitespace tokens between
   trailing punctuation and inline GFM footnote references before fragment
   construction, while leaving footnote definition starts (`[^label]:`)
   untouched. Trailing punctuation after atomic spans is grouped in the same
   pass, and GFM footnote references that immediately follow inline code or
   links (including opener-coupled spans) stay attached to the preceding
   punctuation cluster. Date-component predicates are applied by
   `try_match_date_sequence` in `span_helpers.rs` before
   `determine_token_span_observed` performs the standard punctuation and link
   grouping pass.

4. **Post-processing and rendering.** The `postprocess` module applies
   `merge_whitespace_only_lines` and then `rebalance_atomic_tails` so
   whitespace-only wrap artefacts and isolated tails are normalized before the
   fragments are rendered back into output lines. `wrap_preserving_code` passes
   its configured wrap width into `merge_whitespace_only_lines`; that pass must
   compare any projected inline-code tail carry against the same width before
   moving an atomic code span onto a following content line. `render_line` in
   `src/wrap/inline/wrapping.rs` converts each finished fragment line into
   Markdown text. Its `strip_leading_carry_whitespace` flag removes carry
   whitespace that the fitter attaches to the start of wrapped continuation
   lines; it is set only when `wrap_preserving_code` has already emitted at
   least one line, so intentional leading whitespace on the first output line
   is preserved. Every non-final line loses all of its trailing spaces: the
   wrapper chose that break, and two or more spaces there would render as a
   hard break the source never wrote. Only the final line keeps the source's
   trailing spaces, which is where a source hard break sits, because the
   paragraph writer ends a wrapped segment at each one.

### Block classification

**`BlockKind::ThematicBreak`**

Classified by `classify_block` when the shared classifier reports
`LineClass::ThematicBreak`: three or more `-`, `*`, or `_` characters,
including spaced runs such as `- - -`. The shared classifier ranks thematic
breaks above list items, so a spaced run is a break rather than a bullet. A
thematic break passes through wrapping on its own line and never enters
paragraph accumulation. Table separator rows such as `|---|` contain pipes and
remain table rows.

**`BlockKind::LinkReferenceDefinition`**

Classified when indentation is fewer than four columns and
`LinkReferenceMatcher::is_definition` matches the line.

**`LinkReferenceMatcher`**

Centralizes link reference regex access. `production()` returns the workspace
matcher; callers inject `&LinkReferenceMatcher` (or a copy) into query methods
rather than reading global statics directly. `is_definition(line)` classifies
complete link reference definitions. `is_bare_label_only(line)` classifies
split definitions whose destination may follow on the next line.
`is_url_continuation_line(line)` accepts indented destination continuation
lines with an optional inline title, but rejects indented Markdown-prefixed
blocks so lists and blockquotes still use normal block handling.
`standalone_title_need(line)` returns `None` when the line is not a definition,
`Some(true)` when no inline title is present, and `Some(false)` when a title is
already on the same line. `is_standalone_title_line(line)` matches title
continuation lines per `CommonMark` spec §4.7 (at most three leading spaces,
title in `"…"`, `'…'`, or `(…)`). Known limitation: nested or escaped brackets
inside link labels are not supported (for example, `[label [nested]]` or
`[\[escaped\]]`).

**`LinkTitleWindow`**

Explicit state for link reference continuations in `wrap_text` and
`replace_ellipsis`. Starts `Closed`. Callers pass each classified definition to
`observe_definition(line, matcher)`, which opens `AwaitingStandaloneTitle` for
a bare definition or `AwaitingUrlContinuation` for a label-only definition.
While a title is expected, `observe_next_line(line, matcher)` returns
`Some(EmitVerbatim)` for blank or title lines (and closes the window), or
`Some(Reprocess)` when the line is ordinary prose (closing the window, so the
caller processes it normally).

After a label-only reference definition, `observe_bare_label()` opens
`AwaitingUrlContinuation`. A valid indented destination emits verbatim; if the
destination does not include an inline title, the window advances to
`AwaitingStandaloneTitle` so the following line may still be a standalone
title. Blank lines and inline-title destinations close the window. Markdown
prefixed blocks return `Reprocess`, close the window, and allow normal block
classification to handle the line. Fence entry calls `observe_fence_context()`
to reset the window.

`InlineFragment` carries the rendered fragment text, its precomputed display
width, and a `FragmentKind` tag. That construction-time classification lets the
`is_whitespace`, `is_atomic`, and `is_plain` predicates answer all later
questions without repeating ad hoc string inspection in the post-processing
passes. Inline code spans, Markdown links, and GFM footnote references use
atomic fragment kinds, so the wrapper never inserts a break inside their
Markdown syntax.

After grouping, `join_touching_fragments` (in `src/wrap/inline/touching.rs`)
merges any two neighbouring fragments whose seam has no whitespace, reading the
text at the seam rather than the fragment kinds because grouping sometimes
couples a leading space into a fragment. Whitespace fragments are then the only
break opportunities `textwrap` sees, so no wrap can add a space to the rendered
text (issue #561). `render_line` trims every trailing space from a line the
wrapper broke, since two or more would render as a hard break; only the final
line keeps the source's own trailing spaces.

The inline span builder uses the private `is_trailing_punctuation_token`
helper, via `extend_punctuation`, to keep trailing punctuation attached to
links and code spans while token groups are being formed. Markdown delimiters
that open syntax are not treated as trailing punctuation, which avoids
classifying arbitrary ASCII punctuation as link suffixes.

The `postprocess` module exists because greedy line fitting alone does not
reproduce the repository's historical whitespace semantics. The first pass
merges whitespace-only wrap lines into adjacent content, and the second pass
rebalances a trailing atomic or plain fragment only when the destination line
still fits within the configured width.

Merging can fold a whitespace-only wrap away entirely, so the layout handed
back to `fit_fragments` may hold no lines at all. Both the flush decision in
`fit_fragments` and the penultimate-line lookup in `flush_boundary_link` treat
"fewer than two lines" as nothing to flush; neither indexes the layout without
first proving the index exists. Callers must not assume a wrap of non-empty
input produces at least one line.

### Shared wrapping width decisions

`src/wrap/width.rs` owns the shared width decisions used by paragraph,
continuation and inline-code wrapping. It measures complete strings through
`crate::table::canonical::display_width` and provides `remaining`, `available`,
`near_full`, `fits`, `fits_carry`, `fits_spaced`, `extend` and `joined_width`.
The width module and these functions are internal to the wrapping module. See
the [Unicode width contract](architecture.md#unicode-width-handling) for the
measurement and join boundaries.

### Measuring wrapping work

The [width contract](architecture.md#unicode-width-handling) distinguishes
fragment widths from provisional token sums. The width tests compare
incremental fitting against full recomputation. To profile allocations after
`make test`, use the resulting `wrap` integration test executable's `--list`
output to find the four `growing_paragraph` cases. Run each case separately
under `valgrind --tool=memcheck --leak-check=no` with `--exact` and its full
test name. Compare total heap allocations and bytes for 128 and 2048 words,
then for the same counts of continuation chunks. Record the executable revision
and profile with the results. The counts include fixture construction and the
test harness.

### Key types and functions

Table: Key types and functions.

<!-- markdownlint-disable MD013 MD055 MD056 MD060 -->
| Symbol                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | File                                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------- |
| `LinkReferenceMatcher`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `src/wrap/link_reference.rs`          |
| `LinkTitleWindow`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `src/wrap/link_reference.rs`          |
| `classify_block`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `src/wrap/block.rs`                   |
| Wrapping width decisions                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `src/wrap/width.rs`                   |
| `InlineFragment`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `src/wrap/inline/fragment.rs`         |
| `Event`, `Observer`, `ObserverHandle`, `FragmentKind`, `SpanKind`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `src/wrap/observer.rs`                |
| `classify_fragment`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `src/wrap/inline/fragment.rs`         |
| Character and fragment predicates (`is_inline_code_token`, `looks_like_link`, `looks_like_footnote_ref`, `looks_like_bracketed_reference`, `is_month_name`, `is_ordinal_day`, `is_numeric_day`, `is_year`, …)                                                                                                                                                                                                                                                                                                                                                                                                | `src/wrap/inline/predicates.rs`       |
| Span grouping helpers (`merge_code_span`, `try_couple_footnote_reference`, `try_couple_bracketed_reference`, `try_match_date_sequence`, …)                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `src/wrap/inline/span_helpers.rs`     |
| `try_couple_inline_link_after_opener`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | `src/wrap/inline/span_helpers.rs`     |
| `normalize_footnote_ref_spacing`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `src/wrap/inline/normalize.rs`        |
| `build_fragments`, `render_line`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `src/wrap/inline/wrapping.rs`         |
| `wrap_preserving_code` (wires `TracingObserver`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `src/wrap/wiring.rs`                  |
| `determine_token_span`, `determine_token_span_observed`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `src/wrap/inline/span_grouping.rs`    |
| `merge_whitespace_only_lines`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `src/wrap/inline/postprocess.rs`      |
| `rebalance_atomic_tails`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `src/wrap/inline/postprocess.rs`      |
| `width::measure`, `width::remaining` and `width::available` for prefix indentation and content budgets                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `src/wrap/width.rs`                   |
| `width::joined_width` for the whole candidate, passed by `src/wrap/continuation.rs` to `should_emit_verbatim_for_width`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `src/wrap/width.rs`                   |
| `width::extend`, `width::near_full`, `width::fits`, `width::fits_carry` and `width::fits_spaced` for inline layout                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | `src/wrap/width.rs`                   |
| `ParagraphWriter`, `wrap_with_prefix`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | `src/wrap/paragraph/mod.rs`           |
| `ParagraphState`, `PrefixLine`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `src/wrap/paragraph/mod.rs`           |
| `PendingPrefix`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `src/wrap/paragraph/pending.rs`       |
| `ContinuationMode`, `TailReflow`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `src/wrap/paragraph/pending.rs`       |
| `conforming_source_lines_for_overlong_span` — Retains conforming authored boundaries only inside a cross-line code span that would be overlong when joined.                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `src/wrap/paragraph/spanning_code.rs` |
| `emit_pending_with_verbatim_continuation` — Emits a pending prefix plus raw continuation for ambiguous inline-code source.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `src/wrap/paragraph/mod.rs`           |
| `drain_pending_prefix` — Takes the deferred prefixed segment and clears plain paragraph buffers before final emission.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `src/wrap/paragraph/mod.rs`           |
| `pending_prefix_for_next_segment` — Selects the original pending prefix for the first deferred segment, then the continuation indent for later segments.                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `src/wrap/paragraph/pending.rs`       |
| `apply_continuation_chunk` — Centralized join/update/dispatch entry point that reconciles a single continuation chunk with the active `PendingPrefix` buffer.                                                                                                                                                                                                                                                                                                                                                                                                                                                | `src/wrap/continuation.rs`            |
| `join_pending_continuation`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `src/wrap/continuation.rs`            |
| `starts_inline_citation`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | `src/wrap/tokenize/mod.rs`            |
| `opening_fence_run_len` — Measures the length of an unescaped backtick run at the start of a byte slice; used to identify opening code-span fences.                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `src/wrap/tokenize/scanning.rs`       |
| `position_after_close(text, search_start, fence_len)` — Walks `text` from absolute byte offset `search_start` to find the first closing backtick fence of exactly `fence_len` characters. Escaped closing candidates (backtick runs preceded by an odd number of backslashes) are recorded but skipped; a literal (unescaped) closing fence is returned unless an iterative forward look-ahead confirms that fence is itself the opener of a subsequent balanced span, in which case the earlier escaped candidate is returned instead. Returns `None` when no matching close exists or `fence_len` is zero. | `src/wrap/tokenize/scanning.rs`       |
| `scan_continuation_span_state` — Incrementally scans a continuation string given a known open fence length, returning the remaining open fence length or `None` when all spans are balanced; used to avoid O(N²) rescanning of the accumulated pending text.                                                                                                                                                                                                                                                                                                                                                 | `src/wrap/tokenize/scanning.rs`       |
| `handle_backtick_fence` — Tokenizes an inline code span from the opening fence byte offset and delegates closing-fence detection to `position_after_close`.                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `src/wrap/tokenize/parsing.rs`        |
| `should_emit_verbatim_for_width` — Measures a pending continuation joined with its separator.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `src/wrap/continuation/spacing.rs`    |
| `handle_pending_continuation`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `src/wrap/pending.rs`                 |
| `scan_code_suffix_end`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `src/wrap/tokenize/scanning.rs`       |
| `has_inline_code_structure`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | `src/wrap/inline/fragment.rs`         |
<!-- markdownlint-enable MD013 MD055 MD056 MD060 -->

`ContinuationMode` in `src/wrap/paragraph/pending.rs` selects normal joining,
opener-at-EOL tight joining, or original-line verbatim flushing for
`PendingPrefix`. The private `code_span_trim` module provides
`trim_code_span_edge_spaces` for metadata-guided trimming of synthetic
code-span boundary spaces.

`SpanKind` in `src/wrap/observer.rs` records how a grouped token span behaves
while `determine_token_span_observed` walks the stream: `General` for ordinary
prose, `Code` and `Link` for atomic inline spans, `FootnoteRef` when a footnote
marker has been promoted or grouped with preceding punctuation, and
`BracketedRef` for a bare numeric bracket reference such as `[1]` that has been
coupled to its opening bracket.

### Design constraints

- **Public API stability.** `mdtablefix::wrap::wrap_text`, `Token`, and
  `tokenize_markdown` must not change their signatures or observable behaviour.
- **Shared fence tracking.** `tokenize_markdown()` in
  `src/wrap/tokenize/mod.rs` uses the same `FenceTracker` implementation as
  `wrap_text` and `src/wrap/fence.rs`, rather than a local boolean, to track
  whether the tokenizer is inside a fenced code block. Once a structural
  opening fence is observed, the tokenizer emits the opener, every interior
  line, and the matching closer as `Token::Fence`, then resumes inline
  tokenization for following prose. Every line inside an open fence preserves
  its byte content verbatim, so post-wrap transforms such as `--ellipsis`,
  `--renumber`, `--breaks`, and `--fences` cannot mutate fenced code block
  bodies. This behaviour was introduced for issue `#329` in PR `#343`,
  including nested literal fences whose marker run is shorter than the active
  outer fence.
- **Atomic fragments.** The inline fitter never introduces a new break inside
  inline code spans, Markdown links, or GFM footnote references. These
  fragments move as a unit when they would overflow the target width. A
  conforming source boundary already inside an overlong cross-line code span
  may instead be retained; Markdown renders that soft break as a space. Opening
  punctuation that immediately precedes an inline code span or link is grouped
  with that span during token grouping so the opener is not left on the
  previous line. Trailing punctuation after those spans follows the same
  grouping rules. GFM footnote references that immediately follow inline code
  or link spans without intervening whitespace are coupled to the preceding
  punctuation cluster, so the marker is not wrapped onto the next line alone.
  Inflectional affixes (`s`, `'s`, `ed`, `ing`) and hyphenated compounds that
  immediately follow a closed backtick fence are absorbed into the code token by
  `scan_code_suffix_end` in `src/wrap/tokenize/scanning.rs`; the combined
  token is recognized as atomic by `has_inline_code_structure` in
  `src/wrap/inline/fragment.rs`, so wrapping treats the full string as one
  unit. A non-whitespace token immediately before an inline code span is
  grouped forward by the `couple_unspaced_before_code` helper applied from
  `initial_token_span` in `src/wrap/inline/span_grouping.rs`. This makes
  unspaced runs such as `` **bold**`code` ``, `` pre-`LLMPort` ``, and
  `` (API-`Foo`) `` atomic, because emitting a line break inside one would
  introduce a space when the next pass rejoins the paragraph. Whitespace
  remains a break opportunity, so separately spaced inline code spans may still
  wrap independently.
- **Hard breaks.** Trailing two-space hard breaks must survive on the emitted
  line where they occur. A source hard break ends its wrapped segment, so it is
  always on the segment's final line, the only line `render_line` keeps
  trailing spaces on; a break the wrapper chooses never carries them.
- **Verbatim blocks.** Fenced code blocks must pass through unchanged, along
  with the other non-paragraph block kinds detected by `classify_block`.
- **Prefix width.** `wrap_with_prefix` measures the complete prefix through
  the shared wrapping width module before computing available text width, so
  non-ASCII prefix characters (e.g. `「` in CJK blockquotes) are accounted for
  correctly. See the [width contract](architecture.md#unicode-width-handling).
- **Cross-line code spans.** When a prefixed line contains an unclosed inline
  code span, `PendingPrefix` buffers the continuation until the span closes.
  The wrapper does not introduce a new break inside the span. If the joined
  span exceeds the width, it may preserve conforming authored boundaries inside
  the span, including the correct repeated or indented continuation prefix,
  while prose outside the span remains eligible for ordinary greedy reflow.
- **Prefixed tail deferral.** When the first line of a prefixed block exceeds
  the available width, `ParagraphWriter` defers it through `PendingPrefix` so
  the continuation and lazy continuation lines below it are folded into the
  same wrapped output. `wraps_to_tail` and `continuation_folds_tail` in
  `src/wrap/paragraph/mod.rs` decide whether folding is safe: a tail that would
  re-parse as a different block stays separate, which covers a tail indented by
  four or more columns (indented code), a tail that repeats its blockquote
  marker, and a footnote definition tail. Emitting a bare tail instead would
  let the next pass fold the lines below into it, so the formatter would never
  converge.
- **Closing fence detection.** Backslash escape checks apply only while
  detecting opening backtick fences in ordinary Markdown text. Once a code span
  is open, backslashes in the span content are literal bytes and must not make
  a matching closing fence invisible. All tokenizer entry points that close
  code spans use `position_after_close` so they also reject candidate closers
  embedded in a longer backtick run.
- **Tokenizer byte offsets.** Callers should pass UTF-8 byte offsets at
  `char_indices()` boundaries. A `&str` is already valid UTF-8, so these checks
  concern offsets into valid text. An offset inside a multibyte scalar is
  rejected with helper-specific fallbacks: `scan_while` and
  `scan_code_suffix_end` return the supplied start, `collect_range` returns an
  empty string for a rejected range, and `position_after_close`,
  `parse_link_text`, `parse_link_url` and `looks_like_image_start` return
  `None` or `false`. These fallbacks differ by helper; they do not promise to
  clamp offsets to `text.len()`.

  `text.len()` is itself a valid boundary, even though `char_indices()` does
  not yield it: it is the position just past the last scalar, and helpers that
  scan forwards legitimately accept it. Offsets **strictly beyond**
  `text.len()` are invalid and take the same fallback as an interior offset, so
  `position_after_close` returns `None` rather than wrapping or panicking.
  Reversed ranges (`start > end`) are also rejected, returning the empty
  string, rather than being silently reordered.

  `looks_like_image_start` additionally rejects any `idx` that is not a
  character boundary and uses `checked_add` for the step past the `!`. The
  unchecked form advanced to the byte after the multibyte scalar, which could
  land exactly on `[` and report an image start from an impossible position; at
  `usize::MAX` it panicked in debug and wrapped in release.

  Tokenization itself is unchanged by these guards: every caller already
  iterates character boundaries, so the rejections describe unreachable
  positions rather than a behaviour change to reachable input.
- **Width-aware inline-code carries.** `merge_whitespace_only_lines` receives
  the active wrap width from `wrap_preserving_code`. Before carrying a previous
  inline-code tail across a single-space wrap artefact, it must compute the
  projected destination line width and skip the carry when that projection
  would exceed the configured width.
- **`WRAP_COLS` public constant.** `mdtablefix::process::WRAP_COLS` is
  exported as `pub` so that integration tests can reference the production wrap
  width instead of hard-coding `80`. When writing tests that depend on the
  column boundary (for example, wrap-boundary edge-case tests), import and use
  `WRAP_COLS` as the single source of truth. Do not duplicate the literal value
  `80` in test code.

Refer to `docs/adrs/0002-textwrap-wrapping-engine.md` for the rationale behind
replacing `LineBuffer` with `textwrap`.

## Observability

### Dependency

`tracing = "0.1"` and `metrics = "0.24"` are the runtime observability
dependencies, used by the library and the executables. `tracing-test = "0.2"`
and `metrics-util = "0.20"` are test-only dev-dependencies; use them only in
tests (e.g. `DebuggingRecorder`). Traced tests should use the in-repo
`test_macros::traced_test` rather than `tracing_test::traced_test` directly,
because it rebuilds the `tracing` interest cache after the subscriber is
installed, so a callsite first used before that install cannot remain cached as
`Interest::never()` and lose the test's log lines (see `test-macros/src/lib.rs`
for the full rationale). The crate does not install a global subscriber or
metrics recorder. Executables and test harnesses that want log output must
install their own subscriber (e.g. `tracing_subscriber::fmt::init()` in `main`).

`Cargo.toml` also declares `googletest = "0.14"` and `pretty_assertions = "1"`
as dev-dependencies, though neither has a use site in the tree today. They are
retained because the ExecPlan's Decision log records them as accepted on
explicit owner instruction, with the narrowing of `EP-M5` as the mitigation
rather than removal (see `docs/execplans/check-option.md`, the "keep
`googletest`, `pretty_assertions`, and `rstest-bdd` despite the review's
objection" entry).

`tracing-test` is enabled with its `no-env-filter` feature. By default the
`tracing_test::traced_test` attribute that `test_macros::traced_test` wraps
installs a per-crate environment filter capturing only events emitted from the
test's own crate. Cargo builds each integration test under `tests/` as its own
crate, so such a test would silently miss events emitted from the `mdtablefix`
library crate and its `logs_contain(...)` assertions would fail even when the
event fires. The `no-env-filter` feature removes that filter, so
integration-level traced tests observe the library's instrumentation. Keep this
feature enabled when adding end-to-end traced tests that assert on library
events.

### Inline classification observer boundary

The `Observer` trait in [src/wrap/observer.rs](../src/wrap/observer.rs) is the
sole boundary between inline-wrapping domain logic (tokenizing, span grouping,
and fragment classification under `src/wrap/tokenize/` and `src/wrap/inline/`)
and any diagnostics backend. Domain helpers never reference `tracing` directly;
they emit a domain-level `Event` through a `&mut ObserverHandle<'_>` — an alias
for `Option<&mut dyn Observer>` — threaded through the wrapping pipeline.
`Event` variants carry only cheap, borrowed data: indices, flags, and `&str`
slices. `TracingObserver` in
[src/wrap/tracing_adapter.rs](../src/wrap/tracing_adapter.rs) is the only
production adapter and translates each `Event` into the crate's `tracing`
records; it owns every vendor-specific concern, including the
`tracing::enabled!` level gate and any derived value that costs more than a
copy. `NoOpObserver`, also declared in `observer.rs`, is the crate's other
`Observer` implementation; it is `#[cfg(test)]`-only and discards every event.

This is the abstraction's ownership and reuse policy, per the
abstraction/port/helper policy in `AGENTS.md`:

- **Ownership:** the `Observer` port and the `Event`/`FragmentKind` types are
  owned by `crate::wrap`. They are not exposed outside the crate.
- **Permitted call sites:** only the inline wrapping, tokenizing, and
  classification domain helpers under `src/wrap/tokenize/` and
  `src/wrap/inline/` may accept an `ObserverHandle` parameter and call
  `observer.observe(...)`.
- **Composition point:** `src/wrap/wiring.rs` is the only production module
  that constructs `TracingObserver`; its `wrap_preserving_code` builds the
  adapter and delegates to `wrap_preserving_code_observed` in
  `src/wrap/inline/wrapping.rs`. No module under `src/wrap/inline/` or
  `src/wrap/tokenize/` names `tracing` or `TracingObserver` outside its own
  test modules.
- **Composition rule:** when a new diagnostics need arises, add an `Event`
  variant and a matching arm in `TracingObserver::observe`. Do not import
  `tracing` into a domain module, and do not add a second adapter; if another
  backend is ever required, it must implement `Observer` rather than replacing
  `TracingObserver` inline.

See [ADR 0015](adrs/0015-observer-boundary-for-tracing.md) for the rationale.

### Log levels

Use `debug!` for high-value classification outcomes: fragment kind, parsed
token length, span promotion result, parsed blockquote prefix, and fence-state
transitions. Use `trace!` for branch-level checks: predicate matched, prefix
mismatch, unterminated bracket, rejected blockquote prefix, and incompatible
fence marker. Never emit at `info!` or above from library code.

### Field naming

Use the stable structured field names `token_length`, `kind`, `start`, `end`,
`width`, `reason`, `is_image`, `row_index`, `cell_count`, `error_category`,
`pattern`, `span_kind`, `has_following_colon`, and
`follows_space_before_colon`. Blockquote and fence events additionally use
`line_len`, `prefix_len`, `depth`, `inner_len`, `open_depth`, `marker_len`,
`open_marker_len`, and `transition`. Line-ending events use `crlf_count`,
`lone_lf_count`, and `selected_ending`, and every reporting boundary adds
`operation` and, for a file, `path` (the library rewrite reports both; standard
input has no path). The binary's per-file analysis span adds `mode`, `outcome`,
and `elapsed_seconds`. These events are content-free: never include raw
Markdown, blockquote prefixes, fence info strings, or other document content.
Executables remain responsible for installing subscribers.

Blockquote parsing emits `blockquote prefix parsed` or
`blockquote prefix rejected`. Fence tracking emits `fence state changed` with
the `open`, `matching_close`, or `implicit_close` transition, and
`fence marker did not change state` with the `unchanged` transition. The
corresponding `reason` values are `no_blockquote_prefix`,
`blockquote_depth_decreased`, and `incompatible_active_opener`.

The in-place rewrite in `src/io/replace.rs` follows the same discipline.
`replace_file` carries a `debug` span whose only field is the target `path`. The
`path` field is span metadata rather than a metric label, and the replacement
path's metrics use only fixed label values, so target paths cannot create
unbounded metric cardinality; the crate installs no recorder. Inside it,
`target metadata read` (trace), `temporary file created` (debug, with
`attempt`), `temporary file written` (debug, with `bytes`),
`temporary file synced` (debug), `target mode applied` (debug, through the
temporary file handle after sync and before the rename),
`destination read-only attribute cleared` (debug, on a read-only Windows
destination, immediately before the rename), and `target replaced` (debug) mark
the success path; `temporary name rejected` (trace, with `attempt` and
`reason = "already_exists"`) marks the retry path;
`temporary file removed after failure` (trace), `temporary file cleanup failed`
(debug, with `error_category` from `io::ErrorKind`), and
`temporary file mode could not be cleared` (debug, with `error_category` from
`io::ErrorKind`, on Windows, where a read-only temporary file has its attribute
cleared before it can be deleted) mark the cleanup path; and `rewrite declined`
(debug, with `error_category = "symlink_target"`) marks a symbolic-link target.
`replacement failed` (debug, with `error_category` from `io::ErrorKind`) marks
a failed metadata read, temporary-file creation, or write/swap.
`destination mode restore failed` (debug, with `error_category` from
`io::ErrorKind`) marks a swap that failed after the destination's read-only
attribute had been cleared and whose original attribute could not be put back;
that restoration is best effort, so a failure to restore never masks the reason
the swap failed. None of these events carry file content.

The binary's own boundary follows the same discipline. `record_analysis` in
`src/metrics.rs` opens a `debug` span named after it around one file's
analysis, carrying `mode` and the display `path` on entry, and `outcome` and
`elapsed_seconds` recorded once the analysis has run — the same names and
values the per-file counters use, so a trace and a metric select the same
files, and a subscriber can tell a `--check` analysis from an `--in-place` one.
A failed analysis also emits `analysis failed` (debug, with `error_category`
from the same bounded `category` the error counter labels with: `not_found`,
`permission_denied`, `declined`, or `other`). The `path` is the display path
the user wrote and is span metadata rather than a metric label, so two files
called `a.md` in different directories stay distinct in a trace and still cost
no cardinality. The `operation` field already reaches the same trace: the
line-ending report this analysis emits carries `"file"`.

The `git` invocation boundary in `src/select/git_ls_files.rs` follows the same
discipline. `GitLsFiles` wraps every invocation in a `debug` span named `git`
carrying `operation` (`ls_files` or `rev_parse`), `outcome` (`success` or
`error`), and `elapsed_seconds`, and one `debug` event per invocation repeats
`operation` and `outcome`; a failing invocation adds `failure`, the bounded
category `GitListError::category` in `src/select/git_failure.rs` returns:
`program_not_found`, `spawn`, `nonzero_exit`, or `no_git_dir`. A span is not a
line, so a test asserting what happened reads the event and a host drawing a
timeline reads the span. Nothing traced there is a path or Git's own diagnostic
text: the adapter's own diagnostics relay Git's words to a user, while a
telemetry field does not.

Table: Structured field names emitted by tracing instrumentation.

| Field                        | Type            | Used in                                                 | Meaning                                                           |
| ---------------------------- | --------------- | ------------------------------------------------------- | ----------------------------------------------------------------- |
| `token_length`               | `usize`         | fragment, link, footnote events                         | Character count of the text that was classified or parsed         |
| `kind`                       | `?FragmentKind` | `fragment classified`                                   | The computed fragment classification                              |
| `start`                      | `usize`         | span events                                             | Byte offset where the span begins                                 |
| `end`                        | `usize`         | span events                                             | Byte offset where the span ends (exclusive)                       |
| `width`                      | `usize`         | span events                                             | Display-column width of the span                                  |
| `reason`                     | `&str`          | rejected, unchanged, or fence-state decisions           | Stable diagnostic category for any decision                       |
| `is_image`                   | `bool`          | `link or image parsed`                                  | `true` when the link token is an image literal (`![]()`)          |
| `pattern`                    | `&str`          | `matched date sequence`                                 | Stable name of the matched date pattern, never document text      |
| `span_kind`                  | `?SpanKind`     | footnote-coupling events                                | How the grouped span behaves while tokens are walked              |
| `has_following_colon`        | `bool`          | whitespace and footnote coupling events                 | `true` when a colon directly follows the footnote reference       |
| `follows_space_before_colon` | `bool`          | `declined footnote reference coupling`                  | `true` when the reference follows whitespace and precedes a colon |
| `row_index`                  | `usize`         | table-row events                                        | Zero-based index of the parsed logical row                        |
| `cell_count`                 | `usize`         | table-row events                                        | Number of cells in the parsed logical row                         |
| `error_category`             | `&str`, Debug   | declined, discarded, replacement, and analysis failures | Stable category or I/O error kind for a failure                   |
| `result`                     | `bool`          | `footnote reference checked`                            | Whether the checked token is a footnote reference                 |
| `attempt`                    | `u32`           | `replace_file` events                                   | Zero-based index of the temporary-file creation attempt           |
| `bytes`                      | `usize`         | `replace_file` events                                   | Byte length of the formatted replacement that was written         |
| `line_len`                   | `usize`         | blockquote-prefix events                                | Byte length of the examined source line                           |
| `prefix_len`                 | `usize`         | blockquote-prefix events                                | Byte length of the recognized blockquote prefix                   |
| `depth`                      | `usize`         | blockquote and fence events                             | Current blockquote nesting depth                                  |
| `inner_len`                  | `usize`         | blockquote-prefix events                                | Byte length after removing the blockquote prefix                  |
| `open_depth`                 | `usize`         | fence-state events                                      | Blockquote depth of the active fence opener                       |
| `marker_len`                 | `usize`         | fence-state events                                      | Length of the currently recognized fence marker                   |
| `open_marker_len`            | `usize`         | fence-state events                                      | Length of the active opening fence marker                         |
| `transition`                 | `&str`          | fence-state events                                      | Stable fence-state transition category                            |

For example, a domain helper emits a borrowed event without touching `tracing`,
guarding the call so an event is emitted only when the handle is `Some`:

```rust
if let Some(observer) = observer.as_deref_mut() {
    observer.observe(Event::FragmentClassified {
        token: text.as_str(),
        kind,
    });
}
```

`TracingObserver` then gates it and derives content-free metadata from the
borrowed token, which is never itself recorded:

```rust
Event::FragmentClassified { token, kind } if tracing::enabled!(tracing::Level::DEBUG) => {
    debug!(token_length = token.chars().count(), kind = ?kind, "fragment classified");
}
```

### Metrics

The in-place replacement in `src/io/replace.rs` emits five counters and one
histogram through the `metrics` façade. `describe_metrics` registers their
descriptions exactly once per process behind a `std::sync::OnceLock`.

- `mdtablefix_io_replace_total` increments once per replacement, whichever
  entry point made it, and carries one label, `outcome`, with the value
  `success`, `unchanged`, or `failure`. `unchanged` is a conditional
  replacement whose condition did not hold (`Ok(false)`): the target no longer
  held the text it was read as, so nothing was written.
- `mdtablefix_io_replace_duration_seconds` is a histogram of replacement
  durations in seconds, with the unit declared by `metrics::Unit::Seconds`. It
  is recorded once per replacement, from either entry point, with the same
  `outcome` label as `mdtablefix_io_replace_total`. Failures are recorded too,
  so a replacement that stalls before it fails is visible rather than missing
  from the distribution.
- `mdtablefix_io_temporary_name_collisions_total` counts each candidate
  temporary name rejected because it was already taken. It carries no labels.
- `mdtablefix_io_temporary_name_exhausted_total` counts each replacement
  abandoned when all 16 candidate names are taken. It carries no labels.
- `mdtablefix_io_temporary_cleanup_failures_total` counts each temporary file
  a replacement that did not complete could not remove. It carries no labels:
  the replacement is already reported, as `failure` or as `unchanged`, by
  `mdtablefix_io_replace_total`. The cleanup is best effort, so a failure to
  clean up never masks the reason the replacement failed, and the count is the
  only signal that a stale temporary file was left beside the target.
- `mdtablefix_io_symlink_declined_total` counts each symbolic-link target
  declined with `InvalidInput` before any temporary file was created. It
  carries no labels, and separates that decline from the other ways a
  replacement can fail.

The wrapping path emits two metrics from `src/wrap/metrics.rs`, recorded at the
`wrap_text` boundary rather than inside the domain modules, so the wrapping
helpers stay free of vendor-specific instrumentation:

- `mdtablefix_wrap_total` counts wrapping invocations with one label, `outcome`,
  whose value is `reflowed` when the wrapping changed at least one line and
  `unchanged` when it returned the text as it found it.
- `mdtablefix_wrap_duration_seconds` is a histogram of one invocation's
  duration in seconds, with the unit declared by `metrics::Unit::Seconds` and
  the same `outcome` label. The timer starts before the lines are wrapped and
  is read once `wrap_lines` returns, so the sample measures the wrapping work
  alone: choosing the outcome label and recording the metrics are outside it.

The two descriptions are re-registered on every invocation rather than cached
in a `OnceLock`. A description reaches only the recorder active at that moment,
so a process-wide cache would bind it to the first recorder present — the no-op
recorder when a host wraps before installing one, or another thread's local
recorder — and later recorders would receive samples with no unit or
description.

`src/wrap/metrics_tests.rs` installs a local recorder and asserts the declared
names, unit, and description, the bounded `outcome` label, and one duration
sample per invocation for both outcomes. It never registers the descriptions
itself: one test wraps once with no recorder active and then asserts that a
recorder installed afterwards still receives both descriptions and units.

Metric cardinality is bounded by construction: every metric name and every
label value is a compile-time constant. Target paths, file names, and error
text are never labels. The target `path` appears only as a tracing span field.

The library emits metrics but never installs a recorder, in line with
`AGENTS.md`. A host application installs one once, as early as practical in
startup, for example `metrics::set_global_recorder(...)` or an exporter such as
`metrics_exporter_prometheus::PrometheusBuilder::install()`. With no recorder
installed the emission macros are no-ops, so the `mdtablefix` CLI stays silent
unless a host wires one in.

`src/io_metrics_tests.rs` uses `metrics_util::debugging::DebuggingRecorder`
through `metrics::with_local_recorder` on the test thread and asserts the
emitted metric names, the counts for a success, for a conditional replacement
that declined as `unchanged`, for an occupied candidate name, for an exhausted
name space, for a declined symbolic link, and for a temporary file the cleanup
could not remove, plus the bounded label set: only the `outcome` key, with only
the values `success`, `unchanged`, and `failure`. The tests also assert that
each counter carries a description, that the histogram's declared unit is
seconds, and that exactly one sample is recorded per replacement for each of the
`success`, `unchanged`, and `failure` outcomes. The symbolic-link case is
Unix-only, like the repository's other symlink tests.

#### Binary metrics

The binary is a separate crate, so it cannot reuse the library's declarations;
`src/metrics.rs` declares its own under the same convention. The names describe
what a run did rather than what one replacement did, and the label set stays
bounded for the same reason: `mode` is one of `print`, `in_place`, `check`, or
`diff`, `outcome` is one of a fixed set per instrument, and no path is ever a
label.

- `mdtablefix_run_total` counts runs by `mode` and `outcome`, where the outcome
  is the exit status as a user sees it: `success`, `drift`, or `error`.
- `mdtablefix_file_total` counts analysed files by `mode` and `outcome`, where
  the outcome is `changed`, `unchanged`, or `error`.
- `mdtablefix_file_duration_seconds` is a histogram of one file's analysis in
  seconds, with the unit declared by `metrics::Unit::Seconds`, carrying the
  same two labels. The duration is measured around the analysis alone, so a
  file that waited behind another on the parallel analysis pool does not carry
  that wait in the distribution.
- `mdtablefix_file_error_total` counts failed analyses by `category`, a fixed
  name derived from the `io::ErrorKind` in the chain — `not_found`,
  `permission_denied`, `declined` for this tool's own refusal to replace a
  symlink, and `other` for everything else, including an error with no
  `io::Error` at all.

The changed-or-unchanged distinction is the byte comparison the analysis itself
made, so the label a host aggregates and the exit status the run reports cannot
disagree about whether a file drifted. `record_analysis` records the same
distinction on the span it opens, described under field naming above.

`src/metrics_tests.rs` and `src/metrics_file_tests.rs` install a local recorder
through `metrics::with_local_recorder` and assert the declared names, units,
and descriptions, the label sets, and the counts for each outcome; the runner
tests do the same for `mdtablefix_run_total`.

### Performance discipline

Guard any expression that performs non-trivial work with
`tracing::enabled!(Level::DEBUG)` or `tracing::enabled!(Level::TRACE)` before
computing the value. Domain emitters hand `TracingObserver` only cheap borrowed
data — indices, flags, and `&str` slices copied by reference — never a
pre-computed `chars().count()`. The adapter performs that derived work, such as
Unicode length counts, only inside the guarded match arm, so a disabled
subscriber performs no derived-payload work at all.

#### Benchmarking the observer boundary

The `benches/wrap_observer.rs` Criterion benchmark protects that invariant. Run
it with:

```sh
make bench

# or, equivalently:
cargo bench --features bench-internals --bench wrap_observer
```

The `bench-internals` feature exposes `#[doc(hidden)]` shims in
`src/wrap/bench_internals.rs`; it is never enabled in production. The benchmark
covers three cases over large, realistic wrapping inputs (prose mixed with
inline links, inline code, and footnote references):

- `wrap_text_realistic_document` — the public `wrap_text` path over a
  multi-paragraph document, which always runs through `TracingObserver`.
- `inline_wrapping/observer_none` — the inline hot path with no observer
  attached (`ObserverHandle` is `None`), the pure-domain baseline.
- `inline_wrapping/tracing_observer_disabled` — the same inline input through
  `TracingObserver` with no DEBUG or TRACE subscriber installed.

The last two cases are not expected to produce identical timings.
`tracing_observer_disabled` still pays, per event, a dynamic dispatch through
`dyn Observer`, the match over `Event`, and one `tracing::enabled!` check —
costs `observer_none` avoids entirely because it emits no events. The invariant
under test is narrower: with tracing disabled, **no derived-payload work** runs
(the Unicode length counts stay inside `TracingObserver` behind its
`tracing::enabled!` gates), so the residual overhead stays small and roughly
constant per event rather than scaling with token length.

Read the pair as a bounded-overhead check, not an equality check, and judge it
per emitted event: the overhead per event should stay small and stable, or
equivalently, total overhead should grow no faster than the event count. A gap
that grows faster than the event count indicates derived-payload work has
leaked back onto the hot path.

Before merging a change in this area, run the gates below and treat every
warning as a failure. `make bench`, `make test`, and `make lint` each deny
warnings themselves, so a new warning fails the run rather than scrolling past.

- Rust changes: `make check-fmt`, `make lint`, `make test`, and `make bench`.
- Markdown changes: `make markdownlint`, `make fmt`, and `make nixie`.

### Security considerations

Tracing events must not include raw document content. Record content-free
scalar metadata instead, such as indices, lengths, fragment kinds, and stable
error categories. In particular, do not rely on downstream subscribers to
redact link, footnote, table-row, or token text.

### Instrumented functions

The inline-wrapping, tokenizing, and classification helpers under
`src/wrap/tokenize/` and `src/wrap/inline/` are no longer decorated with
`#[tracing::instrument]`; they emit `Event` values through the `Observer` port
described in
["Inline classification observer boundary"](#inline-classification-observer-boundary)
instead. The instrumented entry points that remain all sit outside the wrap
domain, at the reflow, I/O, metrics, and process boundaries. Update the tables
below when adding new domain events or new instrumented entry points.

Table: Instrumented functions and their logging levels and fields.

| Function                    | Level        | Fields                                                                  |
| --------------------------- | ------------ | ----------------------------------------------------------------------- |
| `parse_rows`                | trace, debug | `skip(trimmed)`; `row_index`, `cell_count`, and `error_category` events |
| `replace_file`              | debug        | `path` (in); emits the in-place rewrite events                          |
| `replace_file_if_unchanged` | debug        | `path` (in); emits the in-place rewrite events                          |
| `record_analysis`           | debug        | `mode`, `path` (in); `outcome`, `elapsed_seconds` (recorded)            |
| `GitLsFiles::run`           | debug        | span `git`: `operation` (in); `outcome`, `elapsed_seconds` (recorded)   |

Table: Domain events and their tracing output.

Events whose outcome varies emit one of two messages, so they appear once per
message.

| Event                        | tracing message                                               | Level | Fields                                                                      |
| ---------------------------- | ------------------------------------------------------------- | ----- | --------------------------------------------------------------------------- |
| `FootnoteReferenceParsed`    | `footnote reference parsed`                                   | debug | `token_length`                                                              |
| `LinkOrImageParsed`          | `link or image parsed`                                        | debug | `token_length`, `is_image`                                                  |
| `FootnoteEndNotFound`        | `footnote end not found`                                      | trace | `start`, `reason`                                                           |
| `FootnoteLabelRecognized`    | `footnote label span recognized`                              | trace | `start`, `end`, `token_length`                                              |
| `FootnoteRefChecked`         | `footnote reference checked`                                  | trace | `token_length`, `result`                                                    |
| `DateSequenceMatched`        | `matched date sequence`                                       | debug | `start`, `end`, `pattern`                                                   |
| `DateSequenceGrouped`        | `determine_token_span grouped date sequence`                  | trace | `start`, `end`, `width`                                                     |
| `WhitespaceFootnoteCoupling` | `coupled whitespace before colon-suffixed footnote reference` | debug | `span_kind`, `token_length`, `has_following_colon`                          |
| `WhitespaceFootnoteCoupling` | `declined whitespace coupling before footnote reference`      | debug | `span_kind`, `token_length`, `has_following_colon`, `error_category`        |
| `FootnoteReferenceCoupling`  | `coupled colon-suffixed footnote reference after whitespace`  | debug | `span_kind`, `token_length`, `has_following_colon`                          |
| `FootnoteReferenceCoupling`  | `coupled footnote reference into current span`                | debug | `span_kind`, `token_length`, `has_following_colon`                          |
| `FootnoteReferenceCoupling`  | `declined footnote reference coupling`                        | debug | `span_kind`, `token_length`, `follows_space_before_colon`, `error_category` |
| `FragmentClassified`         | `fragment classified`                                         | debug | `token_length`, `kind`                                                      |

`FootnoteReferenceParsed` and `LinkOrImageParsed` are emitted from
`parse_link_or_image` and `find_footnote_end` in `src/wrap/tokenize/parsing.rs`;
`FootnoteEndNotFound` and `FootnoteLabelRecognized` are emitted from
`find_footnote_end` in the same module. `FootnoteRefChecked` is emitted from
`looks_like_footnote_ref` and `ends_with_footnote_ref` in
`src/wrap/inline/predicates.rs`. `DateSequenceMatched` is emitted from
`try_match_date_sequence` in `src/wrap/inline/span_helpers.rs`, where the
matched pattern is known; the over-width date fallback remains behaviour-only
and emits no event. `DateSequenceGrouped`, `WhitespaceFootnoteCoupling`, and
`FootnoteReferenceCoupling` are emitted from `determine_token_span_observed` in
`src/wrap/inline/span_grouping.rs`, which is where those grouping decisions are
made. The two coupling events report only when the token concerned really is a
footnote reference, so they describe grouping decisions rather than every
whitespace run. `FragmentClassified` is emitted from
`InlineFragment::new_observed` in `src/wrap/inline/fragment.rs`.

Because the adapter owns every `tracing` call, all of these records carry
`mdtablefix::wrap::tracing_adapter` as their target rather than the module that
made the decision, and none of them sit inside a `#[tracing::instrument]` span.
The snapshots below pin that shape.

### Tracing-event snapshot tests

The stable structured fields above are pinned by `insta` snapshots so that
accidental changes to a tracing event's level, target, message, or field set
are caught in review. Each test attaches a `TracingObserver` so the events pass
through the adapter exactly as they do in production. They live next to the
code whose events they pin:

- `src/wrap/inline/fragment_tracing_snapshots.rs` – `fragment classified`.
- `src/wrap/inline/span_helper_tracing_tests.rs` – date-span events.
- `src/wrap/tokenize/parsing_tracing_snapshots.rs` – link, image, and footnote
  events.
- `src/io_tracing_tests.rs` – in-place rewrite events: `temporary file written`,
  `target replaced`, and `rewrite declined`; `replacement failed` is covered by
  a presence assertion rather than a snapshot.

Each is wired into its owning module as a `#[cfg(test)]` `#[path = "…"]`
submodule so the snapshot test sits beside the code it pins while keeping the
production module within the 400-line limit. The `.snap` fixtures live under
the neighbouring `snapshots/` directory.

A test captures events with the in-repo `test_macros::traced_test` attribute,
then normalizes the captured lines through the shared
`crate::wrap::tracing_snapshot_support::normalize_event_lines` helper before
asserting the snapshot.

#### `normalize_event_lines` helper

`tracing-test` prefixes every captured line with a volatile timestamp and span
context, which would make raw snapshots non-deterministic.
`normalize_event_lines(lines, message)` retains only the lines containing
`message`, strips the volatile prefix up to the event level (`TRACE`/`DEBUG`),
trims trailing whitespace, and joins the survivors. The level, target, message,
and structured fields are preserved verbatim, so the snapshot still fails if
any of those change.

Re-use policy for this helper:

- **Ownership.** Owned by the wrap module
  (`src/wrap/tracing_snapshot_support.rs`) and gated behind `#[cfg(test)]`; it
  is `pub(crate)` test-support code, not part of any public or runtime API.
- **Permitted call-sites.** Only tracing-event snapshot tests. Call it from
  inside a `test_macros::traced_test` function through the injected
  `logs_assert` closure, copying the normalized result into an owned buffer
  before asserting the snapshot after the closure returns (see the modules
  listed above for the canonical shape).
- **Composition.** Do not layer additional normalization on top; if a new event
  needs different masking, extend the helper (and this section) rather than
  post-processing its output at the call-site, so every snapshot shares one
  normalization contract.

## Fences module

The `fences` module in [src/fences/mod.rs](../src/fences/mod.rs) is responsible
for normalizing fenced code blocks before later Markdown transforms run. It
exposes two public functions that are called in sequence:

- `compress_fences(&[String]) -> Vec<String>` conditionally compresses fence
  delimiters of three or more backticks or tildes to exactly three backticks
  when doing so preserves the structural interpretation of the inner content.
  If compression would make inner fence-like content become structural, the
  original outer delimiters are preserved.
- `attach_orphan_specifiers(&[String]) -> Vec<String>` reattaches language
  specifier lines that appear on a separate line before an unlabelled opening
  fence.

Together, these helpers make the rest of the processing pipeline deal with a
single normalized fence, and avoid carrying separate logic for detached
specifier lines.

### Strategy enum

`Strategy` is the canonical private choice for fence-marker rewriting, and
`rewrite_marker` is the only place a marker is respelt. `rewrite_marker` returns
`None` when the line is not a normalization-compatible delimiter, so the type
states the failure rather than making the caller trust a fallback. Its variants
have the following effects:

- `Compress` rewrites the marker to exactly three backticks while preserving
  indentation, dropping a null language specifier.
- `Preserve` retains the original marker character and run length when an
  interior fence would otherwise become structural, with the same null-language
  rule.

The block-level decision is not a separate rule at all: `plan::plan_step`
routes each line, `plan::absorb` accumulates the block's one whole-block
question, and `plan::block_agenda` decides which positions of a released block
are rewritten from `compression_changes_region` — the same kernel predicate the
per-line proof obligation is stated over. The block decision and the per-line
obligation are therefore the same function, not two rules that have to agree.

A block is released on one of four routes: `Step::Close` for a matched close,
`Step::Skip` and `Step::Restart` for the abandoned release, and
`flush_unclosed` for the block the document ends inside — the one route no line
produces, which calls `plan::released_agenda` with `Release::Unmatched`
directly. Every route hands an `Agendum` sequence to `drain_agenda`, which
writes it through `CachedLine::emitted`: a delimiter position consults the
cached rewrite through `rewrite_marker` and falls back to the source line, and
every other position is written verbatim or normalized.

`ParsedLine::observe` is where the compression pass meets the shared kernel: it
calls `FenceTracker::observe_source_fence` once, which returns an
`ObservedFence` holding the transition and the kernel's optional
`LineFeatures`. From that single parse it constructs the `LineFacts` the
planner consumes — the transition booleans, the `LineFeatures`, and the rewrite
flag taken from whether the compressed spelling exists — and keeps them
alongside the two cached `rewrite_marker` spellings, so the block decision and
the recorded transition cannot read the line differently. Every release route
consumes lines captured through that single parse.

### Architecture

The earlier implementation used two slice-and-index helpers,
`orphan_specifier_target` and `orphan_specifier_target_without_language`, to
search forward from the current position. That approach worked, but it split
the lookahead rules across multiple helpers and kept the main loop tied to
manual index management.

The current implementation converts slice traversal into a `Peekable` iterator
and centralizes the forward scan in one private helper, `attach_to_next_fence`.
`attach_orphan_specifiers` now acts as the coordinator: it identifies a
candidate orphan specifier, delegates lookahead to the helper, and otherwise
just pushes unchanged lines into the output.

### `attach_to_next_fence` semantics

`attach_to_next_fence` receives a `Peekable` iterator positioned immediately
after the current orphan specifier line.

It follows these rules:

1. Peek at the next line. If it is blank, consume it, buffer it, and continue
   scanning.
2. If the next non-blank line is a fence whose language is absent, meaning the
   language is empty or the case-insensitive string `null`, consume that fence,
   rewrite it with the normalized specifier and selected indentation, push the
   rewritten fence into the output buffer, and drop the buffered blank lines.
   This preserves the historical skip-blank-lines semantics, so no intervening
   blank lines appear in the output when attachment succeeds.
3. If the next non-blank line is not an attachable fence, stop scanning, push
   the original specifier line to the output, then extend the output with the
   buffered blank lines verbatim.
4. A thematic-break line is never treated as an attachable specifier, even
   though a run of underscores or hyphens matches the specifier pattern. The
   guard is `is_thematic_break`, which takes its decision from the shared line
   classifier, as `format_breaks` does. The two are no longer identical: the
   break pass also preserves Setext underlines in their preceding-line context,
   so a line the fences pass declines to attach is not necessarily one
   `format_breaks` rewrites. The break line and any buffered blank lines are
   emitted unchanged.

This structure keeps the one non-trivial lookahead path local to the helper
instead of spreading it between the main loop and several index-based search
utilities.

### Indentation selection

`attach_specifier_to_fence` controls which indentation is retained on the
rewritten opening fence.

- The fence's own indentation is preferred by default.
- If the fence has no indentation, the specifier's indentation is used.
- If `spec_indent.starts_with(fence_indent)`, the implementation treats the
  specifier's indentation as extending, or matching, the fence's indentation
  and uses it. Equality is allowed, so `starts_with` covers both exact matches
  and deeper indentations.

This rule keeps existing fenced block indentation stable while still handling
the common case where the detached specifier line carried the indentation that
should apply to the fence.

## CLI matrix harness

The CLI matrix harness in [tests/cli_matrix.rs](../tests/cli_matrix.rs) checks
that important option combinations keep working through the real `mdtablefix`
binary. It uses `assert_cmd` to run the command and `insta` to snapshot a
labelled envelope containing the case identifier, execution mode, arguments,
exit status, stdout, stderr, and rewritten file content. Every case runs in a
fresh temporary directory with its fixture staged as `input.dat`, so a mode
that echoes the file it reports echoes the same name in every snapshot. The
`[file]` block is recorded as `<not applicable>` for the read-only modes, which
is what keeps a reporting snapshot free to claim the file was not written.

The base catalogue lives in
[tests/cli_matrix/cases.rs](../tests/cli_matrix/cases.rs). It covers the seven
non-wrap transform flags:

- `--renumber`
- `--breaks`
- `--ellipsis`
- `--fences`
- `--footnotes`
- `--code-emphasis`
- `--headings`

The harness expands every base row into both `--wrap` and no-`--wrap` variants.
It then runs each logical variant as file-to-stdout formatting and with
`--in-place` against an equivalent temporary file. The snapshot test also
asserts that stdout output and the `--in-place` rewritten file are identical
for the same logical case.

### Curated reporting coverage

`--check` and `--diff` report what the printing mode would write, so the
harness exercises them over a curated subset of base rows rather than doubling
every snapshot. A row that joins the subset declares both reporting modes and
therefore runs them in both wrap variants; the self-test
`matrix_reporting_rows_are_curated` holds that declaration to those rules, and
`matrix_cases_expand_to_their_declared_modes` checks that every logical case
runs exactly the modes it declares. The subset is `row_000` (the plain table
case), `row_010` (whose unwrapped variant is already a fixed point, so the
subset covers a file that needs no change as well as one that drifts), and
`row_111` (the frontmatter document boundary).

The reporting modes are measured against the printing mode's own output for the
same document rather than against counts written into the test. Each reporting
run must leave the file unwritten, exit `0` when the printed document already
matches the file and `1` when it does not, and report exactly the edit that
status implies: `--check` prints one `<path> +<n> -<m>` line, and `--diff`
prints a unified diff whose marked lines are those same counts.
`matrix_reporting_modes_agree` additionally requires the two modes to agree on
the counts for the same document. The diff body itself is checked by applying
its hunks to the file, copying the lines no hunk covers as a patch would, and
asserting that the result is exactly the printed document.

Matrix input fixtures live under `tests/data/cli-matrix/` and must use the
`.dat` extension. Do not use `.md` or `.txt` for these fixtures because
`make fmt` runs Markdown formatting and must not rewrite matrix inputs. The
harness has a self-test that rejects non-`.dat` fixtures, and the staging name
above is why: a reporting mode echoes the name the file was given, so only a
`.dat` fixture keeps that name stable in a snapshot.

`make typecheck` runs `cargo check --workspace --all-targets --all-features` to
verify type-correctness without running tests. Use it for rapid feedback during
development before moving on to the full lint and test gates.

Before changing snapshots, run the harness self-tests:

```bash
cargo test --test cli_matrix matrix_case_ids_are_unique
cargo test --test cli_matrix matrix_cases_expand_to_their_declared_modes
cargo test --test cli_matrix matrix_cases_expand_to_wrapped_and_unwrapped
cargo test --test cli_matrix matrix_cases_cover_all_transform_pairs
cargo test --test cli_matrix matrix_reporting_rows_are_curated
cargo test --test cli_matrix matrix_reporting_modes_agree
```

Create or update snapshots only when the behaviour change is intentional:

```bash
INSTA_UPDATE=always cargo test --test cli_matrix cli_matrix_snapshots
cargo test --test cli_matrix
```

Review the generated `tests/snapshots/cli_matrix__*.snap` files before
committing. Snapshot churn across many cases usually means the fixture is too
broad or a shared transform changed behaviour; inspect the labelled case, mode,
and arguments before accepting the new output.

## Cancelling superseded pull-request runs

Every push to a pull request starts a fresh run of each gate. The run already
in flight is answering a question about a commit nobody will merge, and left
alone it holds a runner until it finishes, so the branch pays twice for one
answer. Every workflow a pull request can start therefore carries a concurrency
block:

```yaml
concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
```

Two halves matter, and each fails in a way nothing else would notice.

- **The group keys on the pull request.** A pull-request run groups by the
  pull-request number, so a newer push finds its predecessor. Every other event
  falls back to `github.run_id`, so each push to `main` gets its own group and
  GitHub never drops a pending run for an earlier commit. A constant group is
  the opposite failure: every open pull request shares one queue, and the first
  push anywhere cancels the gates running everywhere else.
- **Cancellation is conditioned on the event.** A literal
  `cancel-in-progress: true` reads as the stricter setting and is a regression.
  A push to `main`, a schedule, and a dispatch have no successor waiting, and
  the run on `main` writes the warm cache and records the coverage that no
  later run repeats.

`pull_request_target` workflows are out of scope. They run against the base
repository to carry a token, and the ones here automate pull-request
housekeeping rather than building, so cancelling one mid-flight is a hazard
with no minutes to win.

## Cognitive complexity gate

Cognitive complexity is gated by Whitaker, not by Clippy. Clippy's
`cognitive_complexity` scores code after macro expansion, so it counts
branching a macro generated, and neither a manifest nor `clippy.toml` enables
it. Whitaker's experimental `macro_aware_cognitive_complexity` gates it at
`max_complexity = 9`, CodeScene's ceiling. `dylint.toml` opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`, and
`make lint-whitaker` runs the suite over the whole workspace. Fix a finding by
extracting named helpers, never by raising the threshold.

## Environment access policy

No production code in this repository reads or writes the process environment
at run time, and the only run-time reads anywhere are the four sanctioned test
composition roots described under [Choosing a seam](#choosing-a-seam).
`make lint` keeps it that way. `clippy.toml` lists `std::env::var`, `var_os`,
`vars`, `vars_os`, `set_var`, and `remove_var` under `disallowed-methods`, and
both package manifests raise `clippy::disallowed_methods` to `deny`, so a new
call fails the lint gate on every target with a diagnostic naming the remedy.
The compile-time `env!` macro is unaffected; it reads Cargo's build-time
values, not the running process.

Both manifests also deny `clippy::allow_attributes` and
`clippy::allow_attributes_without_reason`, so the ban cannot be silenced with a
bare `#[allow]`. Any suppression must be an `#[expect]` carrying a reason,
which warns once it stops applying.

Clippy's own check does not cover an inner attribute, so
`#![allow(clippy::disallowed_methods, reason = "...")]` at the top of a module
would switch the ban off and still pass `make lint`. Nor does the suppression
have to name the lint: `disallowed_methods` sits in the `style` group, so
`clippy::style` and `clippy::all` each do the same, as does a `cfg_attr`
wrapper. `tests/env_access_suppressions.rs` parses every `.rs` file below the
repository root with `syn` and rejects all of them, following `cfg_attr`,
reaching attributes inside function bodies, and walking macro token streams,
since an attribute written in a `macro_rules!` arm is honoured on expansion
while never being parsed as an attribute. The walk starts at the root rather
than at a list of source directories and skips only `target` and dotted
directories, so a build script, bench, example or second binary added outside
`src`, `tests` and `test-macros/src` is scanned like anything else, whether or
not Cargo compiles it. An item-scoped `#[expect]` carrying a reason is left
alone at a sanctioned composition root, and nowhere else. The scan matches the
source path and the enclosing item against `SANCTIONED_ROOTS` in
`tests/support/allow_scan/roots.rs`, which currently names
`write_failure_child` in `tests/rewrite_atomic.rs`, `ambient_variable` in
`tests/support/idempotence_harness.rs`, `command` in
`tests/support/cli_config_fixture.rs`, and `command_in` in
`tests/support/cli_git_fixture.rs`. The same attribute on any other item is an
offence, because exempting every item-scoped `expect` would honour the
attribute rather than the rule: a contributor could write it on any function
and read the environment beneath it. Adding a root is a policy decision, so it
goes in the allowlist, in ADR-0012 and in this section together, with the
argument for why that site can have no seam.

The third root is the one the configuration work added. `Fixture::command`
builds each child process for the process-level configuration tests, and it
must remove from that child every variable carrying the `mdtablefix_` prefix in
any case, because OrthoConfig upper-cases a name before comparing it: measured
on 2026-10-27, `MDTABLEFIX_ELLIPSIS=true`, `mdtablefix_ellipsis=true` and
`MdTaBlEfIx_ElLiPsIs=true` each enabled the transformation. A fixed list of
upper-case spellings would therefore leave the lower-case ones readable on
Linux and macOS. The site has no seam because handing it a pre-scrubbed
environment would remove exactly the ambient input the fixture exists to
exclude.

The fourth is the same shape one fixture over. `command_in` in
`tests/support/cli_git_fixture.rs` builds each child the `--git` end-to-end
tests spawn, and a developer's exported `MDTABLEFIX_ELLIPSIS` would otherwise
change which files those tests report as needing a rewrite. The two fixtures
are separate modules rather than one shared one because each `#[path]`
declaration compiles the module into a different pair of test binaries, so a
combined fixture would carry the configuration cases' tree into the `git`
binaries and every item would have to be reached from both.

Two shapes are refused structurally, neither being a complete attribute where
it is written. A `macro_rules!` arm that forwards the attribute's *path*
(`#[$attr]`) lets its caller supply `allow`, so it is refused at inner scope,
and at outer scope where the arm writes an `env` access or forwards a fragment
the caller fills with code; the `$(#[$meta:meta])*` doc-forwarding idiom,
`#[doc = $text]` and `#[derive($traits)]` are untouched. An `include!` is
refused unless its target is a literal `.rs` path that the walk would reach,
since `rustc` parses an included file as Rust whatever its extension and
resolves it against the file that writes it. A `.rs` extension alone is not
enough: `include!(".generated/bypass.rs")` names a real Rust file under a
directory the walk skips, so the target is resolved against the including
source and every directory it passes through is judged by the same function the
walk descends with. A target that climbs out of the tree is refused for the
same reason. Only directories are judged, because the walk collects a file by
its extension alone. `include_str!` and `include_bytes!` embed bytes and are
not inclusions.

A crate-scoped `#![expect(...)]` is not the sanctioned form: one call anywhere
in the crate fulfils it, so it reports nothing and never warns, which is
`allow` by another name. Raw identifiers are normalized before comparison,
because `r#allow` and `clippy::r#style` are the plain identifiers to the
compiler.

`lint` runs Clippy once, with `--workspace`, which lints every member in its
own right rather than as a capped dependency. Issue #439 made the two packages
one workspace and retired the second, `--manifest-path test-macros/Cargo.toml`
invocation this recipe used to carry.

Clippy is its own recipe line, which is what makes its failure fail the target:
Make runs each line in its own shell and stops at the first non-zero status.
Nothing may stand between a Clippy command and that status. In particular, do
not give one Make's `-` prefix, do not chain commands on one line with `;`, do
not append a `||` fallback other than `|| exit 1`, do not pipe the output, and
do not enable `.ONESHELL` without `-e` in `.SHELLFLAGS`. Under any of those, a
failing Clippy run is reported as success and the gate passes with the policy
broken. `tests/env_access_policy.rs` fails if any of them appears.

The reason is parallelism. A test that sets or removes a variable changes it
for every other test sharing the process, which forces the suite to serialize
around it and leaves cores idle. Keeping the environment out of the code keeps
the suite parallel.

### Choosing a seam

When a change does need a value the environment supplies, inject it and choose
the shape by how many call sites the boundary has:

Table: Injection shapes and when to use each.

| Shape                      | Use when                                                     |
| -------------------------- | ------------------------------------------------------------ |
| An explicit value argument | One-off configuration. This is the default.                  |
| A narrow reader closure    | A small reusable boundary; tests pass a fixed-value closure. |
| A shared environment trait | Several values and several tests justify it; use `mockable`. |

Do not introduce a trait for one variable read by one caller. Each seam is
owned by the module that needs its value and stays private to it.

A direct read is permitted only at a genuine composition root: `main` or a
function it calls directly to assemble the application, and the four
test-harness roots described below, which are composition roots for the same
reason. Such a site carries
`#[expect(clippy::disallowed_methods, reason = "…")]` on the item itself, never
`allow` and never a module- or crate-wide suppression. The expectation warns
once the site is migrated, so the exception removes itself.

A test harness has composition roots of its own, and the repository has four.
`write_failure_child` in `tests/rewrite_atomic.rs` is the child half of a test
that re-execs this test binary under `ulimit -f`: the process boundary is a
fresh `main`, so the environment the parent composed is the only channel into
it and there is no argument to take instead. `ambient_variable` in
`tests/support/idempotence_harness.rs` reads `PROPTEST_CASES`, proptest's own
knob, set by whoever runs the suite rather than by a caller in this repository;
`case_count` takes the reader as an argument so the fallback is exercised
without it, which is the narrow reader closure from the table above.
`Fixture::command` in `tests/support/cli_config_fixture.rs` and `command_in` in
`tests/support/cli_git_fixture.rs` enumerate the test process's environment to
remove each `MDTABLEFIX_*` name from the child they are about to spawn. There
is no caller to hand them a clean copy: the property under test is that the
developer's exported variable does not reach the child, so an environment
passed in from outside would let the fixture be handed one that never had it.

### Environment variables in subprocess tests

Integration tests spawn the binary through `assert_cmd`. A test that needs a
controlled variable in the child sets it on the command with `Command::env` or
clears it with `Command::env_remove`; `tests/static_regex_lint.rs` does this for
`RG`. Changing the test process's own environment so the child inherits it is
not an alternative, and no test should be serialized to make such a change safe.

Two tests guard this. `tests/env_access_policy.rs` checks the policy's shape:
it fails if any of the six entries leaves `clippy.toml`, if either member stops
denying one of the three policy lints, whether declared or inherited, or if the
`lint` recipe stops running Clippy over every member, every target, and every
feature with warnings denied. There is deliberately no test that compiles a
fixture to prove Clippy fires: that would spend a real compile testing lint
infrastructure (user ruling, 28 November 2026). `tests/env_access_workflow.rs`
checks that CI still runs any of it: the `pull_request` trigger is present, and
neither the job nor the steps that run the lint target and the test suite carry
a condition. A step keeps its `run` value when it is skipped, so nothing else
here would notice an `if: false`. The full rationale is in
[Environment seam taxonomy](adrs/0012-environment-seam-taxonomy.md).

### Stub scripts in subprocess tests

A test that writes a stub script runs it through its interpreter (`bash <path>`,
`sh <path>`) and never executes the file directly. Tests in one binary run as
threads of one process. A thread that forks while another thread's stub is
still open for writing leaves the child holding a write descriptor until it
execs, and executing the stub in that window fails with `ETXTBSY` (#586). The
interpreter only reads the file, so the race cannot arise.

The helpers live in `tests/support/`. `fake_prover_tools.rs` writes the fake
prover-tools runner the Verus harness drives `make` with, and single-quotes its
path, because Make hands the value to a shell. `script_stubs.rs` writes ripgrep
stubs and names each as `./<name>` relative to the guard's working directory,
because the static-regex guard splits `RG` on whitespace.
`static_regex_guard.rs` stages fixtures for that guard and runs it with the
scan directory as its working directory. The regression tests
`verus_harness_issue_586_runner_survives_an_open_write_descriptor` and
`static_regex_issue_586_stub_survives_an_open_write_descriptor` hold a stub
open for writing while it runs, so direct execution fails them
deterministically.

## Configuration layering

`src/config.rs` is a binary-only module: `src/main.rs` declares it and
`src/lib.rs` does not, so the reusable library never names `ortho_config`. Ten
more files belong to it. `src/config_schema.rs` holds the schema and the
constants, and `src/config_extension.rs` parses the extension list a
configuration source supplies; each is split out because the resolution logic
and the concern it carries read better apart, and the split keeps the
production module inside the 400-line limit. The other `#[path]` modules follow
their declaring file: the shared fixture `src/config_test_support.rs`, the
resolution table in `src/config_tests.rs`, the failure cases in
`src/config_error_tests.rs`, the missing-selector case in
`src/config_missing_file_tests.rs`, the environment and selector cases in
`src/config_env_tests.rs`, the `extends` agreement cases in
`src/config_extends_tests.rs`, the generated symlink-layout cases in
`src/config_contains_tests.rs`, and the refusal itself in
`src/config_extends.rs`.

The `extends` pre-scan and the loader have to agree about which file is in play.
`src/config_extends.rs` runs `refuse()` before resolution: it canonicalizes
each candidate, refuses a canonical target that leaves the candidate's
directory with a path-only `ConfigError::UnsafeSymlink` (the v0.12.0 loader
follows such a link and quotes a malformed target's line, so the refusal
restores the confinement the older loader applied), and otherwise reads a
regular in-directory target and refuses a top-level `extends`. A same-directory
link, or a link into a subdirectory, is still judged by its target's contents.
The order matches the loader's canonicalize-first order, but the check and the
read remain separate operations: a writer that replaces the candidate, or a
traversed entry, after the pre-scan can still make the loader inspect a
different file. That is the documented limitation, not a guarantee that both
reads see the same bytes. The unit cases live in `src/config_extends_tests.rs`,
the process-level refusals in `tests/support/candidate_refusals.rs`, and
[ADR 0014](adrs/0014-configuration-layering.md) records the change in its dated
revision history.

`tests/cli_config_dependency_contract.rs` holds that boundary by scanning every
file under `src/` for the framework's name and allowing it only in the six
files named by its `BINARY_ONLY` constant, so a new module that names the
framework fails the suite until it is declared binary-only as well. Five of
those six currently name it; an allowed file that does not is harmless, because
the constant is a permission rather than a claim about content. The list is a
constant in the test, and adding a file to it is a deliberate statement that
the file cannot be reached from `src/lib.rs`; the second test asserts the
reachability half rather than trusting the list. It does so by walking the
module graph from `src/lib.rs` with `tests/support/module_graph.rs`, which
follows `mod` declarations, `#[path]` attributes and `include!` alike, because
text cannot see that `#[path = "config.rs"] mod settings;` reaches the same
file under a name no literal check would recognize. A declaration naming no
existing file is an error rather than a skipped edge, so a resolver that
quietly stopped following one would fail rather than pass. The walker expands
no macros, so a macro whose body or arguments write `mod` is reported as
unanalysable instead of skipped: a `sneak!()` emitting
`#[path = "config_schema.rs"] mod settings;` would otherwise reach a
binary-only file while every file the walk reads stayed clean. A macro invoked
elsewhere with a body that writes no `mod` token remains undetectable, and that
residual gap is recorded in the ExecPlan's `Residual gaps` rather than claimed
away.

The manifest carries a second, coarser half of the same boundary.
`ortho_config` and `serde` are `optional`, the default-on `cli` feature is what
enables them, and a `[[bin]]` declaration gives `src/main.rs`
`required-features = ["cli"]`. A consumer that wants only the reflowing library
writes `default-features = false` and stops compiling `ortho_config` and its
providers; a plain `cargo install mdtablefix` sees no difference. `serde` is
gated the same way, though `html5ever` still brings it in transitively, so the
saving there is that this manifest stops naming it. The feature gates
dependencies and never a `cfg`, so `--all-features` and `--no-default-features`
compile the same library sources and the source scan above stays meaningful in
both. It still is not the whole boundary: with the feature on — which is the
default — the framework is linked into the library's package graph, and only
the module graph keeps it out of the library's own code.

The module resolves settings in one pass and hands the driver a plain
`Settings` struct with no configuration types in its signature, so the code
that formats a file cannot tell where a setting came from. The layers are
composed by hand rather than by the derive's generated loader, for the reason
[ADR 0014](adrs/0014-configuration-layering.md) records: the generated loader
brings its own parser, which adds a hidden `--config-path` and would make this
tool's command line a second, undocumented entry point.
`Cli::parse_validated()` stays the only argument parser, and `ConfigFile` is
used only as a merge target.

The optional `=<BOOL>` value on each switch is declared on `Cli` and
`FormatOpts` by hand, not inherited from the derive: `num_args = 0..=1` with
`require_equals = true` and `default_missing_value = "true"` renders
`--wrap[=<BOOL>]`, and `SWITCH_VALUE` names the placeholder once so the help
text reads the same everywhere. That shape is what makes `--wrap=false` outrank
a configured `true` while leaving `--wrap` alone meaning `true` and `--wrap=80`
a usage error; the four spellings are pinned process-level in
`tests/cli_config_binary.rs`. Because the declaration is explicit, a new switch
has to opt in rather than acquire the behaviour silently, and
`src/config_tests.rs` checks every one of them.

`Settings::resolve` is the process-backed entry point; it names
`process_env_source()` and `process_scan_env_source()` once, at the composition
root, and delegates to `Settings::resolve_with_sources`, which takes the two
shared traits. That split exists for
[the environment seam taxonomy](adrs/0012-environment-seam-taxonomy.md):
discovery only performs named lookups while the merge layer enumerates a
prefix, so the two are separate traits, and a test supplies one `MapEnv` as
both. Nothing in the module reads the process environment itself.

Two rules decide which layer an argument reaches. A value counts as typed only
when `ArgMatches::value_source` reports `ValueSource::CommandLine`, so a clap
default never outranks a configured value and never counts as typing the flag
that carries it — which is what keeps `--md-exts` from demanding `--git` when a
file supplied the list. And a positional file argument outranks a configured
`git`, because a path is the user's own statement of what to act on; `Settings`
states that rule once, so no caller has a second copy to drift from.

`is_typed` in `src/command.rs` is the one test for that provenance, and it
serves both this module and the `--git` requirement. `git_only_flags` applies
it to the four flags that need `--git`, so the requirement is about the flag
being typed rather than about the value it resolved to: the optional `=<BOOL>`
value would otherwise let `--include-untracked=false file.md` pass where a bare
`--include-untracked file.md` is rejected. Keeping one predicate rather than
two is what makes the two readings of "typed" unable to disagree, which is the
defect the split surfaced.

One dependency is worth knowing about. `ortho_config`'s discovery builder
always resolves a Project root from the process working directory, and the
method that would substitute one is crate-private upstream. A test asserting a
compiled-in default therefore also relies on the repository root holding no
`.mdtablefix.toml`; that dotfile is the Project scope's only candidate. A
`mdtablefix/config.toml` at the root is not one, so it would change nothing.
`src/config_tests.rs` states the dependency in its module documentation; if
such a file ever appears at the root, the affected cells fail loudly rather
than passing for the wrong reason. Because the root cannot be substituted,
every claim about the Project scope — its precedence over the User scope, and
the malformed-file diagnostic — is asserted from a child process whose working
directory is the fixture root, not from the in-process tables.

## Coverage publication belongs to `main`

Coverage has two persistent outputs, the CodeScene upload and the ratchet
baseline, and both are written only by `.github/workflows/coverage-main.yml`,
which runs on a push to `main`. Each runner provider keeps its own cache store,
so the baseline is written twice. `coverage-upload`, on a GitHub-hosted runner,
saves it to GitHub's store and hands its figures on as an artefact;
`coverage-baseline`, on Ubicloud, ratchets the same figures and saves them to
the store the Ubicloud pull-request lane reads. The pull-request lane in
`ci.yml` still measures coverage, with `with-ratchet: 'true'`, but it neither
archives the report (`publish-artefact: 'false'`) nor contacts CodeScene. This
is concordat's CV-005.

What the ratchet fails depends on the baseline. With a baseline above the 85%
floor, a pull request fails only when coverage falls below 85%, and a drop of
more than one point warns. A baseline at or below 85% is ratcheted: coverage
more than one point under it fails the pull request.

The split is not tidiness. A pull request from a fork cannot read
`secrets.CS_ACCESS_TOKEN`, so an upload on that lane is silently inert for the
changes that most need review, and CodeScene accepts uploads only for a branch
it analyses, which a pull request head is not.

Three details of the publisher are load-bearing:

- **The upload is guarded by `github.ref == 'refs/heads/main'` as its own
  conjunct.** The push trigger is restricted to `main`, but the workflow also
  answers `workflow_dispatch`, which can name any branch.
- **A run in progress is never cancelled.** The workflow's concurrency group
  sets `cancel-in-progress: false`. A cancelled publisher abandons both its
  upload and its baseline write. With cancellation off, a newer push waits for
  the running one and replaces any run still pending rather than queueing
  behind it, so the newest baseline wins. The pull-request cancellation above
  deliberately does not reach this workflow.
- **The token is bound in no `env`, and only the upload receives it.** A
  `Check CodeScene token` step (id `codescene-token`) runs exactly
  `echo "available=${{ secrets.CS_ACCESS_TOKEN != '' }}" >> "$GITHUB_OUTPUT"`,
  with no `if:` and no `env`; GitHub evaluates the expression before the shell
  runs, so the shell receives only `true` or `false`. The upload runs only when
  that output is `true` and the ref is `main`, and takes the secret directly as
  its `access-token` input, because the upload action is composite and hands
  its step's `env` to the nested steps it runs.

### The coverage publication contract

`make test-workflow-contracts` holds all of this by running
`cv005-contracts check`, the shared contract library in `leynos/shared-actions`
(`packages/cv005-contracts`), from a full commit named by `CV005_CONTRACTS_REF`
in the Makefile; CI runs it in a "Check the CV-005 contracts" step. A fix to
the rules is therefore a pin bump. The target needs `uv`, which fetches the
Python 3.13 the library runs under. The repository's only parameter is
`repository` in `.github/cv005.toml`. The library's own suite proves each rule
refuses the shape it exists to refuse, so this repository keeps no copy of the
readers or the refusal cases.

Every pull-request clause runs over the closure of workflows a pull request can
reach: the ones it triggers, plus every local workflow they call through a
job-level `uses:`, followed transitively. A workflow declaring only
`workflow_call` names no pull request, yet a pull-request job can call it with
`secrets: inherit`, so enumerating triggers alone would leave it outside every
clause. Within that closure the library refuses the token by any reference, a
secret reached by a computed name (`secrets[...]`) or the whole context
(`toJSON(secrets)`), a blanket `secrets: inherit`, the upload action, a direct
`cs-coverage` call, the `codescene.io` host, and a coverage step that does not
ratchet or that publishes its report. The publisher's upload condition is split
on `&&` and refused outright if it contains an unquoted `||`, because `&&`
binds tighter and a leading disjunct would upload a dispatch from any branch
while the ref check still appeared as a conjunct. Workflows are read strictly:
a duplicate key, or a workflow declaring both a quoted and an unquoted `on`
key, is refused rather than silently resolved, and a reading failure exits 2
rather than passing.

The uploader's retired inputs, and its being pinned to a full commit, stay in
`tests/codescene_uploader_contract.rs`. Neither it nor the library says which
commit, so a Dependabot bump needs no edit here.

## The build standard

Development, test, lint, and typecheck builds use the parallel `rustc` frontend
(`-Zthreads=8`) and, on Linux, the `mold` linker (`-Clink-arg=-fuse-ld=mold`).
These are defaults in `.cargo/config.toml`, which Cargo discovers on its own,
so a bare `cargo build` gets them. `mold` ships for Linux only, so the linker
flag lives in a Linux-only table and macOS and Windows keep their platform
linker. Cargo selects one `rustflags` source rather than merging them, so every
source repeats the same flags apart from the linker.

An assigned `RUSTFLAGS` replaces the configuration's flags, so the Makefile
recipes that set it compose the standard's flags onto any inherited value (CI's
`setup-rust` exports one). Three builds are deliberately excluded: the Whitaker
recipe (`lint-whitaker`) assigns the literal `RUSTFLAGS="-D warnings"`, because
Whitaker runs under the toolchain its installer manages and takes none of the
standard (the contract reads that isolated command as exempt); coverage assigns
`RUSTFLAGS` without the fast flags, because a measurement should not depend on
them, and the release recipe and workflow keep the platform linker, because
they assign `RUSTFLAGS` (even an empty value displaces the configuration).
Cargo has no per-profile `rustflags`, so a direct `cargo build --release` takes
the configuration's flags unless `RUSTFLAGS` is assigned too.

On Linux, install `mold` before building: the configuration names it, so a
build without it fails at link time. CI installs it through `setup-rust`'s
`install-mold` input. `tests/build_standard_contract.rs` holds the standard. It
reads the configuration sources, the commands `make -n` prints for each
development target on a Linux host and a macOS host (each keeping the caller's
own `RUSTFLAGS`) and for the release target (the coverage exclusion is checked
in the workflow steps) on a Linux host, and the `setup-rust` steps of the CI
workflows (each must pass `install-mold`), so a flag lost through a recipe or
workflow edit fails there. The decision is recorded in
[ADR 0013](adrs/0013-rust-build-standard.md). The contract runs `make -n`, so a
direct `cargo test` needs GNU make on the `PATH`. It fails when `make` is
missing instead of skipping, so a missing tool cannot read as a pass.
`tests/ci_rustflags_contract.rs` holds the workflow places that assign
`RUSTFLAGS` themselves: the Windows atomic-write job restates the parallel
frontend beside the warning deny at job level, the two coverage steps take the
deny alone, and the two release-build steps state the deny alone in their own
`env:` block so they take the platform linker and not the development flags. A
step is judged by its own `env:` block and a job by its own, so a sibling's, a
comment or a job-level assignment does not stand in.

### Cold-cache allowance for the trybuild tests

`.config/nextest.toml` keeps the 180 s per-test allowance that the coverage
action writes when a repository has no file of its own, and gives the `compile`
tests three times that. They run a nested Cargo that compiles the whole
dependency graph, and a pull request has no warm sccache directory until the
default branch has written one (`setup-rust` owns that directory and only a
push to the default branch writes it). Before that cache exists, the nested
builds can exceed 180 s.

A nextest setup script, `nested-cargo-builds`, runs
`cargo test --locked --test compile` once before nextest starts the binary, so
the nested build is paid for outside every per-test allowance and the tests
that follow reuse it. It runs only when that binary is selected.

### Cranelift

The estate standard is LLVM, so LLVM is the default backend here. The Cranelift
selection in `.cargo/config.toml` is commented out; the
`[unstable] codegen-backend` key and the `rustc-codegen-cranelift-preview`
component stay for an opt-in; a persistent opt-in also needs `SELECTED` set to
`true` in `tests/build_standard_support/cranelift.rs`. See the
[concordat decision record](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md),
with review due 14 May 2027. An inherited `CARGO_PROFILE_*_CODEGEN_BACKEND`
variable can still select Cranelift, and Cranelift does not run destructors
while unwinding, so under an opt-in no test may rely on a caught panic
releasing a guard. The release builds (`ci.yml`'s packaging dry run and
`release.yml`) use the same pinned nightly, and the coverage action keeps LLVM,
since Cranelift cannot instrument coverage. Two `should_panic` tests in
`tests/wrap/spanning_code_spans.rs` replace the `catch_unwind` assertions that
Cranelift cannot unwind through. The Windows atomic-write job
(`windows-atomic-contract` in `ci.yml`) keeps
`CARGO_PROFILE_DEV_CODEGEN_BACKEND: llvm`, because under Cranelift on Windows
MSVC the `cli_matrix` and `wrap` test binaries exit abnormally with
`0xe06d7363`.

## Runner placement

`ci.yml`'s `build-test` runs on `ubicloud-standard-4`. `coverage-main.yml`'s
`coverage-upload` runs on `ubuntu-latest`, and its `coverage-baseline` on
`ubicloud-standard-2`. `build-test` selects its runner with this expression:

```yaml
runs-on: >-
  ${{ (github.event.pull_request.head.repo.fork
  || github.event.pull_request.user.login == 'dependabot[bot]')
  && 'ubuntu-latest' || 'ubicloud-standard-4' }}
```

A pull request from a fork cannot obtain an Ubicloud runner, so it falls back to
`ubuntu-latest`. So does a pull request Dependabot opened: hosted minutes cost
nothing on a public repository, and Dependabot opens many pull requests. The
expression tests the pull request's author, not `github.actor`, because the
actor is whoever triggered the run, so a person pushing to a Dependabot branch
would flip the runner. A push and a dispatch have no pull request, so both
values are empty strings (falsy) and the expression selects Ubicloud; a
Dependabot pull request therefore builds cold on the hosted pool.

The lanes are `standard-4` rather than the estate's `standard-2` on a measured
shortfall: on two vCPUs two trybuild compile tests in `tests/compile.rs` exceed
nextest's 180 s allowance, cold and warm (runs 36556931315 and 36558819122),
where four vCPUs pass them.

The writer sits on Ubicloud because Ubicloud's cache proxy is scoped by ref. A
pull request's Ubicloud lane reads a warm main scope only when a main job on
Ubicloud writes it, so a lane can move to Ubicloud only after its main writer
has.

An Ubicloud runner is a self-hosted just-in-time runner, so GitHub's six-hour
cap for hosted jobs does not bound it and a hung job would hold a billable
runner. Every job whose `runs-on` can select Ubicloud therefore states its own
`timeout-minutes`: twice a measured warm Ubicloud run. `coverage-upload` is at
10 minutes (its first standard-4 main run took 4.6 min, run 36568808595) and
`build-test` at 15 (a warm standard-4 run took 6.0 min, run 36574662121). A
fork's pull request restores a hosted cache that main no longer refreshes; fork
pull requests are rare here, and a second hosted writer would pay double on
every main push.

`binstall-packaging` runs every row on GitHub-hosted runners, the Linux row on
`ubuntu-latest` as `release.yml` does. The check is not required, and the run
already waits on its hosted macOS and Windows rows. The contract still reads a
matrix-placed job through its rows: each row that names Ubicloud is judged as a
runner-selection expression, the hosted rows are left alone, and Ubicloud named
under a key the `runs-on` does not read is refused.

`tests/runner_placement/placement_cases.rs` holds this to the files. It
evaluates the expression for a push or dispatch, a same-repository pull
request, a fork and a Dependabot pull request, rejects a literal label,
inverted arms, another label, another condition, a missing Dependabot arm and
an actor test, and asserts an exact inventory of the jobs that can land on
Ubicloud with their ceilings. A change that adds, removes or re-times such a
job fails it until the inventory is updated in the same commit.
`tests/runner_placement/matrix_cases.rs` holds the matrix reading to several
Ubicloud rows at once, as `include` rows and as a top-level list, and generates
matrices: the placements must be exactly the Ubicloud rows under the key the
`runs-on` reads, in order, each judged on its own value, with hosted rows
excluded and rows under an unread key refused.

Queue wait and outcome for a moved lane come from GitHub, so the repository
keeps no metric of its own. The workflow-jobs API
(`GET /repos/leynos/mdtablefix/actions/runs/{run_id}/jobs`) gives each job's
`created_at`, `started_at` and `completed_at`, its `conclusion` and the
`runner_name` and `labels` of the pool that ran it. Queue wait is `started_at`
minus `created_at`, and the labels tell an Ubicloud run from a hosted fork
fallback. A queued or degraded Ubicloud lane shows as a long wait or a missing
`runner_name`.

## 1. Stateful pipeline helpers

Internal state carriers centralize the buffered state used by the conversion
pipeline. Each owns one slice of pipeline behaviour, so the surrounding
functions remain focused on traversal. Keep new parser and wrapping state
machines explicit unless they meet the adoption threshold in
[ADR 0004](adrs/0004-state-machine-abstractions.md). That decision records the
crate research and the local pattern maintainers should follow when changing
stateful helpers.

### 1.1. State-machine adoption checklist

Keep an explicit Rust struct, enum, and event-shaped helper unless every item
below is true. If every item is true, build a small comparison spike before
proposing a dependency:

- the transition graph is larger or more important than its Markdown parsing
  predicates;
- explicit events, rather than source-line predicates, drive transitions;
- lifecycle hooks, recoverable transition errors, or introspection would
  otherwise be duplicated across modules; and
- the spike demonstrates that generated or framework-driven code is shorter
  and more legible than equivalent explicit Rust.

Evaluate `statig` first for a dynamic event-driven machine and `smlang` second
for a compact transition table. Record graph size, event mapping, lifecycle and
error semantics, observability, generated-code legibility, and dependency
adoption risk in an ADR update before adding a crate.

### 1.2. Wrapping continuation state (`src/wrap/paragraph/mod.rs`)

`ParagraphState` owns buffered prose, shared indentation, remembered
continuation indentation, and an optional `PendingPrefix`. `PendingPrefix`
carries the prefix, source lines, synthetic join offsets, available width, and
open-fence metadata while an inline-code span crosses source lines.
`ContinuationMode` selects normalized, tight, or verbatim emission, while
`TailReflow` decides whether prose after a resolved span may remain buffered.
The private `wrap::paragraph::spanning_code` helper preserves a conforming
authored boundary when joining its overlong span would exceed the width; it
restores stored indentation and returns prose outside that span to normal
wrapping. Emit stable `trace!` fields at verbatim-preservation,
prefix-mismatch, and tail-reflow transitions so maintainers can inspect why
output changed.

### 1.3. `HtmlTableState` (`src/html.rs`)

`HtmlTableState` buffers the lines belonging to an HTML `<table>…</table>`
block and tracks the current nesting depth. `in_html()` returns `true` whenever
the buffer is non-empty, so the caller knows a table is still being accumulated.
`push_html_line` appends the supplied line, increments `depth` once for every
`<table>` start tag found on the trimmed line, and decrements it once for every
`</table>` end tag on the same trimmed line. When `depth` returns to zero, the
buffered lines are converted by `table_lines_to_markdown` and the buffer is
cleared. `flush_raw` exists for the fenced-block escape path: it emits the
buffered lines verbatim without conversion, so raw HTML inside a fenced code
block is preserved unchanged.

DOM conversion uses `collect_tables` and `collect_rows` as semantic entry
points. Both delegate traversal to the canonical `collect_matching` walker, so
pre-order traversal, handle cloning, and child borrowing remain consistent.

### 1.4. `DefinitionScanState` (`src/footnotes/renumber/definitions/mod.rs`)

`DefinitionScanState` accumulates the footnote-definition rewrite plan during a
single scan over the input. It borrows the shared `(original → new)` mapping
and the `next_number` counter so renumbering decisions stay consistent with
explicit reference rewrites. Explicit `[^n]:` headers are appended to
`definitions` as soon as they are encountered, producing a `DefinitionLine` per
header in scan order. Ordered-list items that look like candidate footnote
definitions are buffered as `NumericCandidate` entries during the scan and
finalized at the end via `finalize_numeric_candidates`, which drains the buffer
in the order the candidates were discovered, so an item no reference reaches
keeps the position it was written in once the block is sorted by number.

Footnote reference collection, definition scanning, and reference rewriting
classify each source line with `FenceTracker::observe_source_line`. The shared
tracker requires matching marker characters and an equal-or-longer closing run;
a closing marker must have only blank information after it. A fence also closes
implicitly when the blockquote depth drops below its opening depth. This keeps
references, definitions, and numeric candidates inside fenced code blocks
unchanged while prose outside those blocks remains eligible for renumbering.

### 1.5. `ListState` (`src/lists.rs`)

`ListState` maintains an indent stack, a per-indent counter map and a
per-indent content column for ordered-list renumbering.

- `next_number(indent)` first prunes indent levels deeper than `indent` (their
  counters disappear so a future deeper level restarts at 1), pushes `indent`
  onto the stack if it is new, and returns the next sequential number for that
  level. `record_content_column` then stores where the item's content starts,
  measured on the emitted marker so a second pass agrees.
- `end_lists_at(column)` is the one boundary transition. It pops every list
  whose current item cannot contain a block at `column`, that is, whose content
  column is right of it, and drops their counters. `containing_content_column`
  returns the innermost item that does contain an indent, so a heading or break
  is classified relative to that item.
- `apply_block(indent, line, prev_blank)` decides for any other block. After a
  blank line it calls `end_lists_at`. Without one it does so only when
  `list_interrupt::interrupts_paragraph` says the line can interrupt a
  paragraph (a bullet item with text, a block quote, an HTML block of start
  conditions 1 to 6); a fence marker always calls it. Anything else is a lazy
  continuation and prunes only deeper lists.
- `continues_paragraph` sits in front of the numbered-item path: a numbered
  line that is not a `1.`, directly below paragraph text, with no active list
  at its column, is paragraph text and is left as written.

Adding a block kind means deciding whether it interrupts a paragraph and adding
the case to `list_interrupt`'s unit tests and to
`renumber_issue_563_neighbouring_shapes`. The property tests in
`src/lists_tests.rs` hold the whole pass to its invariants: it changes only
numbers, settles in one pass, and ends a list exactly at a block that is left
of the item's content column.

## 2. Test infrastructure

### 2.1. `tests/support/` module

Integration-test helpers are organized under `tests/support/`:

Table: Integration-test support modules and their purposes.

| Module                        | Purpose                                                                                                                                         |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `cli_args.rs`                 | `run_cli_with_args` — invokes the binary with argument-only tests                                                                               |
| `cli_stdin.rs`                | `run_cli_with_stdin` — invokes the binary feeding stdin                                                                                         |
| `fixtures.rs`                 | Shared rstest fixtures (e.g. `broken_table`)                                                                                                    |
| `wrap_assertions.rs`          | Higher-level assertions for wrapping output                                                                                                     |
| `idempotence_harness.rs`      | Shared vocabulary and CLI harness for the idempotence property suites                                                                           |
| `idempotence_generators.rs`   | Document-level proptest strategies                                                                                                              |
| `idempotence_reachability.rs` | Reachability sweeps and their helper predicates, used by the property suite only                                                                |
| `make_reader.rs`              | Parses a Makefile: joins recipe continuations, splits a target's recipe into commands, and expands Make variables                               |
| `policy_reader.rs`            | Judges what was read against the environment-access policy: disallowed methods, lint levels, `cargo clippy` invocations and exit-status masking |
| `allow_scan.rs`               | Walks and parses the repository's Rust sources for suppressions of the protected lints                                                          |
| `allow_scan/discovery.rs`     | Finds the sources the suppression scan reads                                                                                                    |
| `allow_scan/inclusion.rs`     | Judges an `include!` target by where it resolves                                                                                                |
| `allow_scan/meta.rs`          | Judges one parsed attribute for a protected lint                                                                                                |
| `allow_scan/roots.rs`         | Names the composition roots where a direct environment read is sanctioned                                                                       |
| `allow_scan/tokens.rs`        | Reads attributes out of macro token streams                                                                                                     |

Each integration-test file declares the modules it needs via explicit
`#[path = "support/…"]` attributes, keeping inter-test coupling minimal.

The two idempotence suites read their case count from the `PROPTEST_CASES`
environment variable through the `proptest_config` helper in
`tests/support/idempotence_harness.rs`, falling back to 48 when it is unset or
unparseable. The other property suites — `tests/check_properties.rs`,
`tests/check_prediction.rs`, and `tests/static_regex_lint.rs` — pin their own
counts and ignore the variable, so a longer sweep is an environment variable
for the idempotence suites only.

### 2.2. Exported test macros (`tests/common/mod.rs`)

`tests/common/mod.rs` exports two `#[macro_export]` macros available to all
integration-test crates:

Table: Macros for building `Vec<String>` from literals and file lines.

| Macro                    | Purpose                                         |
| ------------------------ | ----------------------------------------------- |
| `lines_vec![…]`          | Builds a `Vec<String>` from string-like values. |
| `include_lines!("path")` | Builds a `Vec<String>` from file lines.         |

`lines_vec![…]` reduces boilerplate when constructing fixture inputs.
`include_lines!("path")` uses `include_str!` at compile time and returns one
`String` per line of the referenced file.

Both macros are exported rather than kept private because Rust's macro scoping
rules require `#[macro_export]` for macros to be visible across
integration-test binary crates. The `#[expect(unused_macros)]` suppressions
that previously guarded them were replaced by the export attribute when it
became clear that multiple test binaries depend on them.

### 2.3. Capability-scoped test filesystem access

Integration tests use `camino::Utf8Path` and `camino::Utf8PathBuf` for runtime
paths and perform filesystem operations through `cap_std::fs_utf8::Dir`.
Absolute paths are retained only for process boundaries such as
`std::process::Command`; reads, writes, metadata queries, copies, and
permission changes use paths relative to an opened directory capability. A test
that has not been converted yet still calls `std::fs` directly; convert it to
the capability pattern when you next change it rather than adding further
direct calls.

The `camino` and `cap-std` crates are normal dependencies because the
production CLI already uses them for file output. The integration suite shares
those dependencies instead of declaring redundant dev-dependencies. This keeps
production and test filesystem semantics aligned while avoiding two independent
version declarations.

`tests/common/fs.rs` owns `TestDir`, the reusable temporary-directory boundary.
It converts `tempfile::TempDir`'s platform path to a UTF-8 path once, opens the
directory capability, and retains the `TempDir` guard for the test's lifetime.
Only integration tests may include this helper. Callers compose it by using
relative paths with `TestDir::directory()` and by deriving an absolute
`Utf8PathBuf` from `TestDir::path()` only when invoking a child process. It
must not absorb fixture-specific logic or production filesystem behaviour.

Repository fixture access remains an explicit ambient boundary. Focused modules
such as `tests/cli_matrix/fixture_io.rs` open `CARGO_MANIFEST_DIR` once and
expose only capability-scoped fixture queries. New tests must follow the same
pattern instead of calling `std::fs`, storing `std::path::PathBuf`, or relying
on `Utf8Path::exists`, which performs an ambient metadata query.

Whitaker's `no_std_fs_operations` lint supports `excluded_paths` for genuinely
unavoidable ambient boundaries. Prefer the capability pattern above; use a
path-level exclusion only when the boundary cannot be expressed through
`cap_std`, and record the reason beside the configuration. See the imported
[Whitaker user's guide](whitaker-users-guide.md#no_std_fs_operations) for the
configuration syntax and segment-matching rules.

### 2.4. `test-macros` crate

The `test-macros` workspace crate provides the `allow_fixture_expansion_lints`
proc-macro attribute. It attaches an item-scoped
`#[expect(unused_braces, reason = "…")]` to contain the `unused_braces` lint
that `rstest` fixture expansion triggers when `fn_single_line = true` is set in
`rustfmt.toml`.

The expectation is attached to the affected fixture because `rstest` adds
braces around a single-expression body during expansion. Its reason records
that upstream limitation. Rust does not report `unfulfilled_lint_expectations`
for an expectation introduced by this attribute macro, so a future `rstest`
expansion that no longer emits the lint does not produce a stale-expectation
diagnostic. Keeping the expectation item-scoped preserves the workspace policy
for every other private item. The positive compile fixture runs under
`#![deny(warnings)]` to verify that the current expansion warning is contained.

Apply it to any fixture function whose single-expression body triggers the lint:

```rust
#[test_macros::allow_fixture_expansion_lints]
#[rstest::fixture]
pub fn broken_table() -> Vec<String> { … }
```

The same crate provides `test_macros::traced_test`, the attribute all traced
tests in this repository use in place of `tracing_test::traced_test`. The
wrapper exists because `tracing-test` installs its global subscriber lazily,
from whichever traced test the harness reaches first. `tracing` decides once,
when a callsite is first used, whether that callsite can ever be dispatched; a
callsite first used before that install finds no subscriber to ask and caches
`Interest::never()` for the life of the process, because installing a global
subscriber does not recompute the cache. The callsite then stays silent, so a
test that asserts on its own log lines fails intermittently, on a schedule set
by which other tests the harness happens to run alongside it.

The wrapper prepends `::tracing::callsite::rebuild_interest_cache();` to the
function body and re-emits `#[::tracing_test::traced_test]`. `tracing-test`
prepends its own initialization to whatever body it is given, so the rebuild
always runs after the install. The ordering is therefore structural rather than
dependent on the test author writing calls in the right order. The full
rationale is in the macro's doc comment in `test-macros/src/lib.rs`.

Apply it to any test that asserts on its own log lines:

```rust
#[test_macros::traced_test]
#[test]
fn a_traced_case() { … }
```

### 2.5. Inline unit-test modules

AGENTS.md caps a source file at 400 lines, so a `#[cfg(test)] mod tests` block
that pushes its production module over the limit moves into a sibling file
wired back in with `#[path]`:

```rust
#[cfg(test)]
#[path = "io_tests.rs"]
mod tests;
```

`src/headings.rs`, `src/io/mod.rs`, and `src/main.rs` use this shape, as do the
tracing-snapshot modules listed under
[Tracing-event snapshot tests](#tracing-event-snapshot-tests). The moved tests
keep their original paths (`io::tests::…`), and `super` still resolves to the
owning module, so unqualified access to its items is unchanged.

#### Fallible helpers in `src/main_tests.rs`

The private filesystem helpers return contextual `anyhow::Result` values:

- `as_utf8(path: &std::path::Path) -> anyhow::Result<&Utf8Path>` reports the
  displayed path when it cannot be represented as UTF-8.
- `entry_names(path: &std::path::Path) -> anyhow::Result<Vec<String>>` returns
  sorted, lossy-UTF-8 entry names and adds context to directory-open and
  entry-read failures.
- On Unix, `set_mode(path: &std::path::Path, mode: u32) -> anyhow::Result<()>`
  adds the path and octal mode to permission-change errors.

Ordinary tests handle these results with `.expect(...)` and a purpose-specific
message. Property tests that call `entry_names` use
`.map_err(|error| TestCaseError::fail(error.to_string()))?`; `?` propagates the
resulting property-case failure.

### 2.6. Platform portability of the test suite

Every tracked file is LF in the repository and checks out as LF on every
platform, because `.gitattributes` pins `* text=auto eol=lf`. The CLI suites
compare fixture and snapshot bytes against output the tool writes with `\n`, so
a CRLF checkout — the default for Git for Windows — would fail those
comparisons for reasons unrelated to the change under test.

Snapshot content has to be platform-independent as well. The CLI matrix
envelope records a process-result *value*, not diagnostic wording:
`tests/cli_matrix/support.rs` renders `ExitStatus` through the private
`status_text` helper, which reports `code: 0`, `code: <n>`, or `no exit code`
for a process that was killed by a signal. `ExitStatus`'s own `Display` is not
portable — an ordinary exit reads `exit status: 0` on Unix and `exit code: 0`
on Windows — so snapshotting it directly would make every envelope a
Windows-only failure. The committed snapshots under `tests/snapshots/`
therefore carry `status: code: 0`, or `status: code: 1` where a reporting mode
is asked about a file that drifts.

`tests/static_regex_lint.rs` is gated whole-file with `#![cfg(unix)]`. The
guard it drives is a `bash` script that shells out to ripgrep, and the tests
stand in for ripgrep with stub scripts that have to carry the executable bit;
on Windows the target compiles to an empty binary rather than failing. Nothing
goes unguarded on that account: the Linux lint job runs the same script over
the same sources through the `check-static-regexes` Makefile target.

A narrower gate follows the same reasoning one item down. `#[cfg(unix)]` on a
test removes that test from a Windows build, so it has to own every symbol that
only it reads: a constant, helper or import left at module level beside tests
every target compiles is dead code once its only reader is gone, and the
`RUSTFLAGS: "-D warnings"` the `atomic write contract (windows)` job sets turns
that into a build failure before any test runs. Such items live inside the same
`#[cfg(...)]` scope as the test, as the inline `mod unix` in
[src/io_metrics_tests.rs](../src/io_metrics_tests.rs) does. The scope is the
enforcement, so no lint rule stands in for it: the Windows job already compiles
the whole suite with warnings denied.

### 2.7. Behaviour-driven scenario tests

`rstest-bdd` features live in `tests/features/`. The scenario bindings are in
`tests/bdd_reporting.rs`, which is its own test binary, and the step
definitions are in `tests/steps/reporting.rs`, declared by the bindings as a
`#[path]` submodule.

Conventions:

- The step definitions must be declared before the bindings. The step registry
  is populated as macros expand, so a binding that expanded first would not yet
  see them, and `strict-compile-time-validation` would report every step as
  missing.
- Both feature files share one set of steps because they describe one analysis
  with two renderings. A step that differed between them would be exactly the
  place the two modes could silently diverge.
- Each scenario has its own `ReportingState` fixture, built by the `state`
  fixture in `tests/bdd_reporting.rs` and injected through `#[from(state)]`.
  The state holds `Slot` fields, so a step borrows the whole state immutably
  and fills one slot, which is what lets `Given`, `When`, and `Then` share data
  without a mutable borrow crossing a step boundary. The state covers the
  scenario's temporary directory, the files as named in argument order, and the
  directory fingerprint from before a run through to the most recent `Run`, or
  the outputs when a scenario repeats the run.
- Every step drives the real binary through `assert_cmd`'s
  `Command::cargo_bin`, so the features specify the command-line contract
  rather than a reimplementation of it. There is no external fixture-file
  directory: the steps create their fixtures on demand with `std::fs::write`
  inside a `tempfile::tempdir()`, writing the ragged or already-formatted
  content and recording the name in argument order. The read-only scenarios
  capture a fingerprint of entry names, bytes, and modification times before
  the run and compare it afterwards.
- [docs/rstest-bdd-users-guide.md](rstest-bdd-users-guide.md) is vendored in
  this repository. It records the framework conventions and the
  `strict-compile-time-validation` feature that `rstest-bdd-macros` is pinned
  with in `Cargo.toml`.

### 2.8. Build and test requirements

`make test` is two workspace-wide `cargo test` invocations, both with
`RUSTFLAGS` set so that warnings are errors:

Table: The `make test` recipe, verbatim from the Makefile.

| Step | Command                                                                       |
| ---- | ----------------------------------------------------------------------------- |
| 1    | `RUSTFLAGS="-D warnings" cargo test --workspace --all-targets --all-features` |
| 2    | `RUSTFLAGS="-D warnings" cargo test --workspace --doc --all-features`         |

The first step compiles and runs every test target — the unit tests in `src/`,
the integration binaries under `tests/`, and the compile fixtures driven by
`tests/compile.rs` — with every feature enabled. The second is not redundant:
documentation tests are not part of `--all-targets`, so `--doc` is the only
invocation that compiles and runs the examples in doc comments, including those
on `mdtablefix::report` and `mdtablefix::io::SourceDocument`. Because both carry
`-D warnings`, a warning raised while compiling a test target or a doctest
fails the gate rather than scrolling past.

The other two commit gates are `make check-fmt` (`cargo fmt --all -- --check`)
and `make lint`
(`cargo clippy --workspace --all-targets --all-features -- -D warnings`). All
three run before a commit. `make markdownlint` covers the documentation changes
that none of the Rust gates see.

`rustix = "1.1.4"` is a development-only dependency that enables its `process`
feature. The Unix permission-test helpers in `src/io_tests.rs`,
`src/main_tests.rs` and `tests/in_place_atomic/failure.rs` use
`rustix::process::geteuid().is_root()` to recognize an effective root user:
permission-denial assertions would be vacuous under root, and the safe API
keeps their UID checks out of `unsafe` code.

#### `make mutants`

`make mutants` runs mutation testing over the selection tree with
`cargo-mutants`, which is not a manifest dependency: install it as a Cargo
subcommand before the target can run, for example with
`cargo install cargo-mutants`. The run reads `.cargo/mutants.toml` from this
checkout:

- `examine_globs = ["src/select/**"]` restricts mutation to the selection
  tree, which the configuration chooses because its correctness rests on
  properties rather than on a transcript.
- `all_features = true` builds each mutant as `make test` does, with every
  feature enabled. The crate declares no features today; the setting means a
  feature added later cannot quietly narrow the run.
- No `additional_cargo_test_args` is set, so the whole suite is the oracle,
  exactly as `make test` runs it.
- `output = "target"` puts the results in `target/mutants.out`, under the
  already-ignored `target/` directory rather than at the repository root.
- `copy_target = false` rebuilds the scratch tree from source rather than
  copying the `target/` directory, which the configuration records as 15 GB
  here. The scratch tree is reused within a run, so the cold dependency build
  is paid once rather than once per mutant.
- `gitignore = true` makes `cargo-mutants` honour `.gitignore` when it builds
  its scratch tree, so ignored build artefacts and mutation output are not
  copied into it. Stated rather than assumed: a copy that ignored `.gitignore`
  would try to copy `target/`, which is 15 GB here, and would copy the scratch
  tree into itself if `TMPDIR` were ever set inside the worktree again.

Two Makefile variables can be overridden on the command line:

- `MUTANTS_JOBS`, default `3`, is passed to `cargo-mutants` as `-j`.
- `MUTANTS_TMPDIR`, default
  `$(HOME)/.cache/mdtablefix/mutants/$(notdir $(CURDIR))`, is created and
  exported as `TMPDIR` for the run. The default is absolute and outside the
  tree under test, and it names the worktree so two runs cannot collide:
  `cargo-mutants`' child processes run inside the scratch copy, where a
  relative path would not resolve, and a suite whose temporary directories
  landed inside this repository would fail the `--git` scenarios that assert on
  being outside one.

The tool reports each mutant as caught, missed, or unviable. A `caught` mutant
is one that made the suite fail, which is the wanted outcome. A `missed` mutant
compiled and survived the suite: the tests do not observe the behaviour the
mutation changed, and the mutant is listed in `target/mutants.out/missed.txt`.
An `unviable` mutant did not build, so no test could have caught it; the tool
counts those apart from the survivors rather than among them. The selection
tree's acceptance criterion is an empty `missed.txt`: a surviving mutant in
`src/select/**` is a gate failure, not a warning.

#### `similar`

`similar` is a runtime dependency of the library, not a dev-dependency. It
serves the reporting domain in `src/report/`: `LineDelta::between` counts
insertions and deletions by iterating `TextDiff::from_lines`, and
`write_unified_diff` renders a unified diff from a `TextDiff::configure()`
value, choosing between Myers and Patience from the `DiffOptions` the caller
supplied. The requirement is `similar = "2.7"` — a caret requirement, so the
resolved version is at least 2.7 and below 3.0 — and both call sites are
written against the 2.x API: the `ChangeTag` variants, the configured algorithm
selection, and the `iter_all_changes` iterator. Widening the requirement to a
3.x line means re-checking both.

`DiffOptions` fields are this crate's own policy rather than `similar`'s. The
context radius is fixed at three lines, matching `git diff`, and the patience
threshold switches algorithm above a line count so that diffing a very large
file stays bounded without a wall-clock cut-off.

### 2.9. Deterministic failure seams

The replacement tests drive three `#[cfg(test)]`-only, per-thread seams. They
are defined in `src/io/swap/seams.rs`, which `src/io/swap/mod.rs` declares and
re-exports under `#[cfg(test)]`:

- `rename_failure_seam` fails the rename half of the swap.
- `cleanup_failure_seam` fails the removal of the temporary file a failed
  replacement left behind.
- `competing_writer_seam` runs a write to the target inside the swap, in the
  window between the two comparisons of it, so a test can land a writer there
  rather than race the scheduler for it.

The rename and cleanup seams are each a `thread_local!` flag with an `arm()`
that sets it and returns an RAII guard, and a `take()` that consumes the arming
and reports whether this call must fail. `competing_writer_seam` is armed with
the write it is to perform instead: `arm()` takes that write as a closure, and
`run(directory, path)` calls it with the directory capability and the target
the swap is working with, so the write captures no path or handle of its own.
All three are per-thread, and all three disarm when the value `arm()` returns
is dropped, so a failing assertion cannot leave a failure armed for whatever
runs next on that thread. The arming is one-shot as well, so each seam fires
for exactly one call.

The rename and cleanup seams exist because the failures they stand in for
cannot be forced deterministically on every platform. A rename a test can make
fail for real fails before the destination is prepared, so the rollback in
`swap_into_place` would otherwise be unreachable. A permission bit that denies
the removal is ignored by a run as root, and an occupied temporary name is
simply retried past: candidate names are a pure function of the target, the
process id and the attempt, so `create_temporary_file` advances to the next one.

`competing_writer_seam` stands in for the opposite case: a write that must be
declined rather than forced to fail. No supported platform's rename compares
contents, which is why the swap compares the target itself a second time,
immediately before the rename; without that comparison a writer arriving after
the first one would be renamed over rather than declined. A test can reach that
window only by racing the scheduler; the seam runs the armed write in it, so
the landing is deterministic. The case that arms it asserts what a decline
promises: the replacement reports that it wrote nothing, the arriving writer's
text is what the target holds, and no temporary file is left beside it. Its
fuller rationale is in `docs/execplans/git-option.md`.

The seams are re-exported under `#[cfg(test)]` in `src/io/mod.rs`.
`src/io_metrics_failure_tests.rs` arms both the rename seam and the cleanup
seam and drives `rewrite`, so the replacement boundary itself, not just the
helper, is exercised and the cleanup counter is asserted. `src/io_tests.rs`
uses the rename seam to assert the destination is restored after a failed swap,
and `src/io_conditional_tests.rs` arms the cleanup seam against a declined
replacement and the competing-writer seam against a write that lands inside the
swap.

## 3. Breaks module – Cow allocation strategy

`format_breaks` in [src/breaks.rs](../src/breaks.rs) returns
`Vec<Cow<'_, str>>` so unchanged lines can be forwarded without allocating.
Lines that do not match a thematic break are emitted as `Cow::Borrowed` slices
into the input `&[String]`. Synthesized thematic-break lines are also emitted as
`Cow::Borrowed`, pointing to the shared `LazyLock<String>` static
`THEMATIC_BREAK_LINE`. Callers that need owned `String` values must call
`.into_owned()` on each item.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the estate canon; do not edit it).
The base ignores Helm chart templates (`**/charts/**/templates/`), so a tracked
file there is passed to yamllint but not checked, and a local `ignore` in
`.yamllint.yml` replaces that entry rather than adding to it. Run it from the
repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.
