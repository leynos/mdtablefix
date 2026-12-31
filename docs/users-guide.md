# User guide

## Command-line usage

```bash
mdtablefix [--wrap[=BOOL]] [--renumber[=BOOL]] [--breaks[=BOOL]]
          [--ellipsis[=BOOL]] [--fences[=BOOL]] [--footnotes[=BOOL]]
          [--code-emphasis[=BOOL]] [--headings[=BOOL]]
          [--in-place | --check | --diff | --list-files] [FILE...]
          [--git[=BOOL] [--include-untracked[=BOOL]] [--md-exts EXT[,EXT...]]
                      [--allow-conflicted[=BOOL]]]
```

A switch takes an optional `=<BOOL>` value. Writing the switch alone means
`true`, which is why every command line written before the value existed keeps
its meaning; writing `=<BOOL>` states the value outright, and is how a
configuration file's `true` is overridden for one run. The equals sign is part
of the spelling: `--wrap false` is read as the bare switch plus the positional
argument `false`, not as a value.

Every named file is formatted, and the result is printed to standard output. If
no file is named, the document is read from standard input and the formatted
text is written to standard output. Alternatively `--git` selects the files
from the Git repository that contains the current directory. The behaviour of
each formatting flag is described in the sections that follow.

| Flag                         | Effect                                                   |
| ---------------------------- | -------------------------------------------------------- |
| `--wrap[=BOOL]`              | Reflow paragraphs and list items to 80 columns.          |
| `--renumber[=BOOL]`          | Renumber ordered lists sequentially.                     |
| `--breaks[=BOOL]`            | Rewrite thematic breaks as a line of 70 underscores.     |
| `--ellipsis[=BOOL]`          | Replace `...` with the ellipsis character.               |
| `--fences[=BOOL]`            | Normalize fenced code blocks where compression is safe.  |
| `--footnotes[=BOOL]`         | Convert bare numeric references into footnote links.     |
| `--code-emphasis[=BOOL]`     | Repair emphasis markers that adjoin inline code.         |
| `--headings[=BOOL]`          | Convert Setext headings to hash-prefixed headings.       |
| `--in-place`                 | Rewrite each selected file instead of printing it.       |
| `--check`                    | Report each file that would be reformatted, without      |
|                              | writing.                                                 |
| `--diff`                     | Print a unified diff for each file that would be         |
|                              | reformatted.                                             |
| `--list-files`               | Print the paths a selection resolves to, without reading |
|                              | or writing them.                                         |
| `--git[=BOOL]`               | Select Markdown files tracked by Git beneath the current |
|                              | directory.                                               |
| `--include-untracked[=BOOL]` | With `--git`, also select untracked files Git does       |
|                              | not ignore.                                              |
| `--md-exts EXT[,EXT...]`     | With `--git`, the extensions to select, replacing the    |
|                              | default `md`, `mdc`, and `markdown`.                     |
| `--allow-conflicted[=BOOL]`  | With `--git --in-place`, rewrite files that carry        |
|                              | conflict markers during a merge, rebase, revert, or      |
|                              | cherry-pick.                                             |
| `--version`                  | Print the version and exit.                              |

_Table 1: The command-line flags._

With `--breaks`, a thematic break inside a blockquote keeps its quote prefix;
for example, `> ---` becomes a `>` marker, a space, and 70 underscores. A break
indented to a list item's content column keeps that indentation, so it stays
inside the item; elsewhere the break is written at column 0. A `---` line
immediately below compatible paragraph text is a Setext heading underline and
remains unchanged, even when only `--breaks` is selected.

### The four file modes

`--in-place`, `--check`, `--diff`, and `--list-files` act on the files a run
selected, and at most one of them may be given. Each requires a source of files:
`mdtablefix --check` on its own is a usage error, because there is no file for
the mode to act on. With no mode flag the tool prints the formatted text, which
is what makes `mdtablefix FILE` and `cat FILE | mdtablefix` interchangeable.

`--check` prints one line per file that would be reformatted, and `--diff`
prints a unified diff per file that would be reformatted. Neither writes
anything: a clean file prints nothing at all. `--list-files` prints the paths
themselves and nothing else, which is how a selection is inspected without
being acted on. `--in-place` rewrites only the files whose bytes would change,
so a file that is already formatted keeps its inode and its modification time.
See [In-place editing](#in-place-editing) for the replacement guarantees.

Standard output is the machine-readable half of the contract: report lines for
`--check`, diffs for `--diff`, paths for `--list-files`, formatted text
otherwise. The summary (`2 files would be reformatted, 1 file left unchanged.`)
and every error go to standard error, so standard output can be piped or
captured on its own.

### Selecting files from Git

`--git` takes the file list from Git rather than from the command line. It may
be combined with any of the four modes and with any formatting flag, and it may
not be combined with file arguments: a run takes its files from one source or
the other, never both. `--git --in-place` reformats a repository's Markdown in
a single invocation, and `--git --check` is the matching gate for a pipeline.

The candidate set is what `git ls-files --cached` reports, which is to say the
index. `--include-untracked` adds the untracked files that Git does not ignore.
Because Git answers the question, `.gitignore` is respected exactly as Git
respects it, and a file added with `git add --force` is selected even though
`.gitignore` names it. `--md-exts` replaces the default extension set, `md`,
`mdc`, and `markdown`; a leading dot and surrounding whitespace are optional, so
`--md-exts .markdown,.MD` selects both. A candidate matches on its last
extension, which is folded to lower case before it is compared, so a value
carrying any further dot — `mdc.` or `tar.gz` — is refused where the command
line is parsed rather than accepted and matching nothing.

Candidates that no longer exist in the working tree — a file deleted but not
yet staged, for instance — and candidates that are not regular files, symbolic
links among them, are skipped without comment. Each is an ordinary repository
state rather than a mistake, and a link is skipped rather than followed for the
reason given under [Symbolic links](#symbolic-links). A candidate whose
classification cannot be read at all — one behind a directory the run may not
traverse, or one reached through a link loop — is not skipped: the selection
stops, the path is named on standard error, and the run exits `2` without
formatting anything, because a run that could not classify one candidate cannot
say which set it would have formatted. A selected path that is not valid UTF-8
cannot be shown, so such paths are counted and the count is reported on
standard error.

The selection is ordered by path, byte-wise, so it does not follow Git's own
order and does not change between runs. `--list-files` prints it, one path per
line, and exits without reading or writing any file content: it is how a
selection is inspected before it is acted on, and how the same set can be
handed to another tool. A selected path that itself holds a line terminator, or
a backslash, cannot be printed as it stands without becoming two lines, so
`--list-files` writes `\n`, `\r`, and `\\` for the line feed, the carriage
return, and the backslash itself (literally backslash-n, backslash-r, and
backslash-backslash in the output); every other path is printed unchanged, so
the one-line-per-path contract holds for every name Git's index can hold.

The stream is escaped rather than plain, and default `xargs` does not decode
it: it splits on spaces as well as newlines, and a quote or a backslash in a
path is its own syntax to it. The pipeline below therefore suits a repository
whose paths hold none of those characters; a consumer that needs every name
exactly — including one holding a space, a quote, or a line terminator — must
decode the escapes itself rather than hand this text to `xargs`.

```bash
mdtablefix --git --list-files | xargs wc -l
```

Selecting nothing is a success. The run exits `0`, prints nothing, and does not
read standard input.

#### Mid-merge safety

Rewriting a file that carries conflict markers restructures the text on both
sides of the boundary, so a later resolution would be made against corrupted
content. `--git --in-place` therefore refuses a selected file that carries
conflict markers while a merge, rebase, revert, or cherry-pick is paused in the
repository: the file is named on standard error, left untouched, and counted as
a failure, so the run exits `2`. Every other selected file is still rewritten.
`--allow-conflicted` overrides the refusal.

The repository is asked immediately before each file is replaced rather than
once per run, so an operation that begins while a long run is still analysing
files is seen by the writes that follow it. A file that carries no conflict
markers is never the reason for asking, so an ordinary repository is not
consulted at all.

The check is deliberately narrow. A file is refused only if it holds all three
marker forms — a line of at least seven `<`, a line of at least seven `=`, and
a line of at least seven `>` — and only while an operation is in progress.
Seven is Git's default marker length rather than its only one: the
`conflict-marker-size` attribute makes Git write a run of exactly the
configured length, and the guard does not read `.gitattributes`, so it accepts
any run of seven or more. The cost is a false positive on a line of eight or
more marker characters, which refuses a rewrite that `--allow-conflicted`
overrides, and that is the safer direction: a guard that demanded exactly seven
would read a longer marker as ordinary Markdown and rewrite an unresolved file.
A document that merely discusses conflict markers inside a fenced example is
therefore rewritten, while one that quotes all three forms during a real merge
is refused; `--allow-conflicted` is the answer to that case. The guard is a
heuristic, not a substitute for `git status`.

Only `--in-place` consults the repository's state, because only `--in-place`
writes. `--check`, `--diff`, and `--list-files` never pay for the second `git`
process.

#### When the selection fails

Outside a repository, and whenever `git` cannot be run or exits non-zero, the
run fails as a whole before any file is analysed, exits `2`, and prints one
line to standard error: this tool's own wording with Git's diagnostic appended.
The process is always `git ls-files`, run without a shell, so nothing a user
typed is ever interpreted as a command.

### Configuration

A repository that formats the same way on every run can state its rule set once
in a configuration file or an environment variable instead of repeating the
flags. Configuration supplies _settings_ — what the tool does — and never the
mode or the file arguments, which stay the invocation's own business. The
configurable keys are the eight transformation switches, `md_exts`, and the two
Git selection switches, `git` and `include_untracked`.

A configured `git = true` is a setting, not a typed flag, so it does not
satisfy the input requirement that every mode carries. `--check`, `--diff`, and
`--in-place` still need either a typed `--git` or at least one file argument,
and `--list-files` still needs a typed `--git`, because a file argument cannot
stand in for that flag. A bare `mdtablefix` with a configured `git = true` does
select from the repository, which is the case configuration exists to serve.

A typed `--git=false` is a typed flag but not an input: it states that no Git
selection is wanted. A mode flag given with it and no file is rejected — with
`--check requires --git or at least one file`, or
`--list-files requires --git` — and exits 2, rather than falling back to
standard input and, in a reporting mode, reporting nothing.

`--include-untracked`, `--allow-conflicted`, `--list-files`, and `--md-exts`
require `--git`, and the requirement is judged on whether the flag was typed
rather than on the value it resolved to. So `--include-untracked=false file.md`
without `--git` is rejected exactly like the bare `--include-untracked`, while
`--git --include-untracked=false` is accepted and simply selects no untracked
files.

A file supplies a key the same way the flag does. This file formats paragraphs,
renumbers lists, and normalizes thematic breaks without any flag being typed:

```toml
wrap = true
renumber = true
breaks = true
```

The file is TOML. Its name is `config.toml` inside a `mdtablefix` directory, or
`.mdtablefix.toml`, and discovery reads it from the locations in the table
below. The scope column says which layer a location belongs to; within one
scope, an earlier row is preferred to a later one.

| Order | Scope    | Location                                                                                                      |
| ----- | -------- | ------------------------------------------------------------------------------------------------------------- |
| 1     | Selected | The path named by `MDTABLEFIX_CONFIG_PATH`, when set and non-empty.                                           |
| 2     | User     | `$XDG_CONFIG_HOME/mdtablefix/config.toml`, then the dotfile beside it.                                        |
| 3     | System   | The same pair under each `XDG_CONFIG_DIRS` entry, or under `/etc/xdg`.                                        |
| 4     | User     | The same pair under `%APPDATA%`, then under `%LOCALAPPDATA%`.                                                 |
| 5     | User     | `$HOME/.config/mdtablefix/config.toml`, then `$HOME/.config/.mdtablefix.toml`, then `$HOME/.mdtablefix.toml`. |
| 6     | Project  | `.mdtablefix.toml` in the working directory.                                                                  |

_Table 2: Where a configuration file is found._

Two cells are abbreviated. Row 3 reads `/etc/xdg` when `XDG_CONFIG_DIRS` is
unset or names no usable directory. Row 5's three paths are the XDG directory
spelled out, then the dotfile in the same directory, then the dotfile in the
home directory itself.

The working directory holds only the dotfile: a `mdtablefix/config.toml` beside
a run's own files is not a candidate.

The scopes stack system below user below project, so the working-directory file
is the **most** influential one, not the least: it is applied last and
overrides a key that a user file also states. This is the opposite of what a
flat reading of the table suggests, and it is deliberate — the file nearest the
work is the one that should describe it. A selected file short-circuits the
whole walk, so `MDTABLEFIX_CONFIG_PATH` is read alone and nothing automatic is
consulted.

Precedence overall is compiled-in defaults, then files, then the environment,
then the command line. A typed command-line flag wins over an environment
variable, which wins over a configuration file, which wins over the default.
The layers stack rather than replace: a file that sets `wrap` and an
environment that sets `breaks` supply both, and only a key stated twice needs a
decision.

Every setting also has an environment variable, spelled `MDTABLEFIX_` followed
by the key in upper case: `MDTABLEFIX_WRAP`, `MDTABLEFIX_RENUMBER`,
`MDTABLEFIX_BREAKS`, `MDTABLEFIX_ELLIPSIS`, `MDTABLEFIX_FENCES`,
`MDTABLEFIX_FOOTNOTES`, `MDTABLEFIX_CODE_EMPHASIS`, `MDTABLEFIX_HEADINGS`,
`MDTABLEFIX_MD_EXTS`, `MDTABLEFIX_GIT`, and `MDTABLEFIX_INCLUDE_UNTRACKED`. A
boolean takes `true` or `false` in any case, and a list may be written with
brackets (`[rst,xml]`), as a quoted list (`["rst"]`), or as bare
comma-separated words (`rst,xml`). A list written with spaces but no commas
(`rst xml`) is a single string, which is not a list, so the run fails rather
than silently narrowing the selection.

`--allow-conflicted` is the one switch neither a file nor the environment can
supply, and it is deliberately excluded. The other Git switches decide _which_
files a run reads; this one decides whether the conflict guard applies to them.
A committed `.mdtablefix.toml` that switched it on would let an
`--git --in-place` run rewrite text across unresolved conflict markers in a
tree the user had merely checked out. The flag itself is unchanged, so the
escape hatch is still there for a user who types it.

Eight failures are worth recognizing, all of which exit `2` with the diagnostic
on standard error and nothing on standard output:

- `MDTABLEFIX_CONFIG_PATH` names a file that does not exist. A named file is
  required, so this is an error rather than a silent fall back to discovery,
  and the diagnostic quotes the path it was given.
- A configuration file exists but cannot be read — typically a permission
  error. The diagnostic names the path and the reason, and the run stops before
  it touches any input file. This holds for a discovered file as well as a
  selected one, even when a file in another scope loaded successfully: a locked
  project file beside a readable user file fails the run rather than silently
  applying the user file's settings, because the run would otherwise format
  under rules the user cannot see.
- A file is not valid TOML. The diagnostic quotes the path, the line and column,
  and the parser's complaint. This applies to a discovered file as well as a
  selected one: a broken `.mdtablefix.toml` beside a good user file fails the
  run rather than being skipped, because running under the user file's rules
  while the project file says something else would be a surprise.
- A value has the wrong type — `wrap = "yes"` rather than `wrap = true`. The
  diagnostic reports the mismatch and nothing else,
  `invalid type: string "yes", expected a boolean`. It names neither the file
  nor the setting, because the value has already been merged by the time a type
  is checked and its provenance is gone. To locate it, search the merged
  configuration files and the `MDTABLEFIX_*` variables that were set for the
  offending value — the quoted `yes`, in this example.
- Two environment variables set the same key as both a plain value and a nested
  object — `MDTABLEFIX_WRAP` and `MDTABLEFIX_WRAP__INNER`, for example. The
  provider cannot merge the two shapes, so it reports the overlapping key and
  both types: ``environment key `wrap` conflicts: found object and bool``. The
  schema has no nested keys, so removing the unintended variable restores the
  run.
- A configured `md_exts` holds an extension this tool rejects. These values did
  not pass through the command line's parser, so the diagnostic names the key:
  `invalid configuration value for md_exts: ...`.
- A configured `md_exts` names no extension at all — `md_exts = []`. The list
  is valid TOML, so only an explicit check catches it, and it is rejected for
  the same reason a value that could never match is: a filter that selects
  nothing would end a `--git` run with an empty result the user could not
  explain from the file they wrote. The command line cannot express this case,
  because `--md-exts` takes at least one value.
- A file uses `extends` to name a parent configuration. This tool does not
  support inheritance, and it refuses the key before the parent is opened. The
  diagnostic names the file that declared it and nothing else. State the
  settings in one file instead.

  The refusal is a safeguard rather than a restriction for its own sake. A
  parent path may point anywhere the invoking user can read, including outside
  the working directory, and the parser quotes a source line when a file is not
  valid TOML. A committed `.mdtablefix.toml` naming an unrelated file could
  then print a line of that file into a log. Refusing the key closes the route
  entirely.

  Only files this tool would actually load are examined. A candidate that is
  not a regular file is reported by the configuration loader itself — naming
  the path and the reason, and quoting no content — rather than being treated
  as a declaration. A symbolic link is resolved before it is judged, but only a
  target that stays inside the candidate's directory is read: a relative link
  to a file in the same directory is followed, so a dotfile repository can link
  `config.toml` to a checked-in file, while a link that leaves the directory is
  refused path-only before its target is opened. That refusal is what keeps a
  committed dotfile link from reading, or quoting a line from, an unrelated
  file. A process that replaces the candidate, or a file the candidate
  traverses, after the check is outside this guarantee.

An unknown key is ignored, so a file written for a newer version still loads. A
missing file at an automatic location is not an error; it simply contributes
nothing. When no configuration is found and no variable is set, a run behaves
exactly as it did before configuration existed.

Every transformation switch takes an optional value, so a configuration can be
overridden in either direction from the command line. A file stating
`breaks = true` is turned off for one run by `--breaks=false`, and one stating
`breaks = false` is turned on by typing `--breaks` alone or `--breaks=true`.
The typed value outranks the file and the environment, as the precedence order
above says.

`--breaks=false` is therefore not a usage error, and this is the one place the
command line gained a spelling rather than keeping its old surface exactly. The
gain is additive: a switch typed alone still means `true`, a value must follow
an equals sign so `--wrap false` keeps `false` as a positional argument, and a
non-boolean value such as `--wrap=80` is still rejected with exit status `2`.

The environment can express `false` too, which is the route that existed first:
`MDTABLEFIX_BREAKS=false` beside `breaks = true` leaves breaks alone. The two
routes agree, and a typed value still outranks the variable when both are
present.

### Exit status

| Status | Meaning                                                       |
| ------ | ------------------------------------------------------------- |
| `0`    | The selection and any required processing succeeded, and no   |
|        | reporting mode found drift.                                   |
| `1`    | `--check` or `--diff` found a file that would be reformatted. |
| `2`    | A file could not be read or rewritten, the selection of files |
|        | failed, or the command line was rejected.                     |

_Table 3: The exit statuses._

An error outranks drift: a run that could not read one file exits `2` even when
another file drifted, so a gate never reports a clean tree from an incomplete
analysis. Drift is a failure only under `--check` and `--diff`; `--in-place`
over drifting files exits `0`, because the drift was the work it was asked to
do. A run whose standard output is closed early — the shape produced by
`mdtablefix --check *.md | head` — exits `0` rather than failing, because the
reader stopped early and that says nothing about the files.

### Reading a report line

A report line is the file's path followed by the line delta of the rewrite, as
two further space-separated fields:

```text
docs/users-guide.md +25 -25
```

Read it from the right: the last field is the deletion count with a `-` prefix,
the field before it is the insertion count with a `+` prefix, and the path is
everything before those two, so a path containing spaces needs no quoting. The
counts come from a line diff between the file's bytes and the text a rewrite
would write, so they count lines replaced rather than edits a reviewer would
tally by hand.

### Line endings and byte-order marks

`mdtablefix` writes the line-ending style that holds the majority of the
document's line endings, and preserves a leading byte-order mark (BOM) only
when the file already has one. Both rules apply in every mode, so `--check`,
`--diff`, and `--in-place` agree on the bytes a file would end up with. See
[Line endings](#line-endings) for the detection rule and its tie-breaks.

Three consequences are worth knowing before running the tool over a repository.

- Detection covers the whole document, including fenced code blocks. A
  predominantly CRLF document whose code samples use LF endings has those
  samples rewritten to CRLF, which is a change to the content of the code
  rather than to its formatting.
- A lone carriage return is content, not a line ending. A file that separates
  its lines with `\r` alone is therefore treated as a single line.
- Neither rule consults `.gitattributes`, because neither is Git's decision to
  make: the extension decides selection and the document decides its ending. A
  repository-wide `mdtablefix --git --in-place` therefore rewrites a mixed file
  to whichever style dominates it, whatever a `text` or `eol` attribute says.

### Trailing newlines

A non-empty result always ends with one line ending, so a file whose last line
is unterminated gains a terminator and is reported as drift, as `+1 -1`. The
rule applies to every mode, including standard input, which prints the bare
terminator even when the input produces no lines; an empty file stays empty.

### Paths that match nothing

A path named on the command line is a path and not a pattern, and `mdtablefix`
does no discovery of its own unless `--git` is given (see
[Selecting files from Git](#selecting-files-from-git)). A shell expands a glob
before the tool sees it, so `mdtablefix --check *.md` in a directory with no
Markdown files passes the literal pattern `*.md`, which is then reported as an
unreadable path and exits `2`. Shells differ in whether that happens: `sh` and
`bash` pass an unmatched pattern through literally, while `zsh` — and `bash`
under `failglob` — refuse to run the command at all, so the exit `2` above
belongs to the shells that let the pattern through. The behaviour is deliberate
either way: a run asked to check a set of files and checking none of them has
not earned a clean tree. A gate over a tree that is not a repository should
expand the list in a way that runs the tool only when there is something to
check:

```bash
fd -e md -e mdc -e markdown -X mdtablefix --check
find . \( -name '*.md' -o -name '*.mdc' -o -name '*.markdown' \) -print0 | xargs -0 -r mdtablefix --check
```

Both run the tool once with every match, and run nothing at all — exiting `0` —
when there are no matches. Both name the same three extensions the default
`--git` selection covers, so a gate outside a repository checks the file types a
`--git` run would.

### Symbolic links

A read follows a symbolic link, so `--check` and `--diff` report a link's
target like any other file. A write declines the link rather than replacing it,
because the rename would turn the link into a regular file; the run reports the
declined link, fails that file, and exits `2`. A link to a file that needs no
changes is not written at all, so it succeeds. See
[In-place editing](#in-place-editing) for the full replacement contract.

A `--git` selection never reaches either case for a link: a link is not a
regular file, so it is skipped during selection, before it is analysed. The
same skip covers a candidate reached through a symlinked directory, so if
`docs` is a link to a directory outside the working tree, `docs/guide.md` is a
regular file but not one inside the selection, and it is skipped rather than
written through the link. See
[Selecting files from Git](#selecting-files-from-git).

## Footnote conversion

`mdtablefix --footnotes` converts eligible prose outside fenced code blocks,
including bare numeric candidates and the final numbered list, into Markdown
footnote links. Footnote references (`[^n]`), definitions (`[^n]:`), and
numeric candidates inside fenced code blocks remain unchanged. Fenced regions
are recognised using matching marker characters and run lengths; a closer must
also have no info string. A fence opened inside a blockquote ends when the
blockquote depth drops below its opening depth.

Conversion runs in three stages, and the order is part of the behaviour. Bare
numeric references are rewritten first, and both references and definition
headers are then renumbered in the order readers meet them, so `[^10]` becomes
`[^1]`. Because those rewrites change the length of the line, they run before
the table reflow and the paragraph wrap measure it, so a single pass settles. A
numbered item in the final list is folded into a definition in the same early
stage when a reference points at it, because the two are matched by the number
they share. Folding the rest of the final list, and reordering the definition
block, runs last, after the layout, because both read the document's settled
block structure. The numbers are final by then, so that last stage leaves them
as they are.

The definition block is sorted by those numbers, so it reads in the order the
text reaches its references, and the definitions no reference reaches follow at
the end, in the order they were written.

## Table reflow

`mdtablefix` reformats Markdown pipe tables so each column is aligned to a
uniform width. The formatter measures each cell using Unicode display width,
which means accented characters, CJK glyphs, and emoji stay visually aligned
after reflow.

Reflow skips alignment when the estimated output exceeds 64 MiB per table or
the estimate overflows. The estimate counts the full possible padding alongside
escaped text, so a table can reach this limit before its actual output would.
Reflow returns the lines it received unchanged. Other enabled transformations,
including HTML conversion, still apply.

A row is a delimiter row only when every cell consists of an optional leading
colon, one or more dashes, and an optional trailing colon. A row of pipes and
spaces (`|  |  |`), a lone dash among empty cells (`|  | - |`), `| - - |`, and
`| :- : |` are therefore ordinary rows, not alignment rows. This is what keeps
a table with an empty header row from being restructured, and the same rule is
applied wherever the formatter looks for an alignment row.

A block that contains a line made only of pipes and spaces is left exactly as
written. Such a line is an empty row in a table, and plain text in a pipe-led
block that has no delimiter row; reflowing would discard it either way.

The exception is a table converted from HTML (see "HTML table conversion"). An
empty `<tr>` becomes such a line, but the table is still aligned: the other
rows are reflowed and each empty row is put back, padded to the width of the
delimiter row.

Continuation rows are preserved during reflow. When a row starts with empty
leading cells because its content continues from the previous row, those empty
cells keep their original column positions instead of collapsing into the first
non-empty cell.

When a table run is followed by a line that opens a new Markdown block — such
as a bullet list item, blockquote, link reference definition, or footnote
definition — `mdtablefix` flushes and reflows the buffered table before the new
block is processed. This applies even when the block-opening line itself
contains a pipe character; it is not treated as a table continuation row. For
example, after a table, `> quote | with pipe` starts a blockquote rather than
extending the table.

Pipe-looking lines indented by four or more columns are preserved as indented
code blocks. For example, a source line with four leading spaces before
`| not | a table |` is emitted verbatim rather than being table-reflowed.

Content inside fenced code blocks is treated the same way. A line beginning with
`|` inside such a block — for example a shell pipeline continuation such as
`| tee /tmp/test.log` — is never treated as a Markdown table row and never
gains an appended trailing `|`.

Literal pipe characters inside cells must be written as `\|`. `mdtablefix`
preserves that escaping during reflow, so a literal pipe remains part of the
cell content rather than being interpreted as a column boundary.

Table-cell payloads preserve arbitrary Unicode characters, including U+001D and
U+001F, during reflow.

## YAML frontmatter

When a document begins with a valid YAML frontmatter block, `mdtablefix`
preserves the entire block verbatim and formats only the Markdown body that
follows it. A frontmatter block begins with `---` as the first line and ends
with `---` or `...`.

This applies to standard CLI formatting as well as options such as `--wrap`,
`--renumber`, and `--breaks`; in particular, `--breaks` never rewrites the
frontmatter delimiters. The library stream functions provide the same
preservation behaviour. Advanced library callers can use
`process_with_frontmatter` to run their own body transform without receiving
the frontmatter lines.

## Ellipsis handling

The `--ellipsis` flag replaces `...` inside table cells with the Unicode
ellipsis character `…` before the table is reflowed. This ensures column widths
are computed from the final emitted glyph rather than from the three-dot source
sequence.

Replacement also runs before paragraph wrapping, so `--wrap` measures the
emitted `…` glyph rather than the three-dot source sequence. A paragraph near
the wrap boundary therefore breaks in the same place on every run.

Literal dot sequences in inline code, fenced code blocks, and four-space or
tab-indented code blocks remain unchanged. An indented code block must start at
the document boundary or after a blank line, heading, closed fenced block, link
reference definition, or markdownlint directive. This matches Markdown's rule
that an indented code block cannot interrupt a paragraph.

The flag also preserves `...` where the dots are semantically significant:
inline links and images, autolinks, bare URLs, link reference definitions and
their destination or title continuation lines, and filesystem-like tokens are
passed through unchanged. For example, a GitHub compare destination containing
`v1...v2` remains a valid URL even when it follows its reference label on the
next line.

## Code-emphasis handling

The `--code-emphasis` flag repairs emphasis markers adjoining inline code
spans. Inside buffered table cells, the repair runs before column widths are
measured, so the reflow uses the final cell text and produces aligned output in
the same pass.

For non-table content, `--code-emphasis` retains its existing behaviour and
repairs the same inline-code and emphasis-marker combinations as before.

## Paragraph wrapping

Pass `--wrap` to reflow prose paragraphs so that every output line fits within
80 display columns. Width is measured in terminal columns, not bytes, so the
wrapper accounts correctly for CJK glyphs, emoji, and accented characters. The
flag does not accept a width parameter.

Line fitting is delegated to the `textwrap` crate using a greedy first-fit
algorithm: each word is placed on the current line if it fits, and a new line
is started otherwise. This produces predictable, diff-friendly output.

Inline code spans (`` `…` ``), Markdown links (`[text](url)`), and inline GFM
footnote references (`[^label]`) are treated as unbreakable units during normal
line fitting. `mdtablefix --wrap` never introduces a line break within an
inline code span; the span otherwise moves as a whole to the next line when it
would exceed the target width. The exception for an already cross-line overlong
span is described below.

Reference-style links such as `[text][reference]` are likewise unbreakable. The
opening `[` always stays with the link label, avoiding leading whitespace
inside link text after continuation indentation is applied.

A colon-suffixed footnote reference in running prose, such as
`subcategories [^96]:`, remains attached to the preceding word. The wrapper
therefore cannot move `[^96]:` to column one, where Markdown would reinterpret
the reference as a footnote definition.

Common English prose dates, such as `25th December 2025`, `19 March 2018`, and
`July 4, 2008`, are also treated as unbreakable inline fragments. This applies
to ordinal-day, numeric-day, and month-name-first forms with full or
abbreviated month names. If a date is wider than the configured wrap width, the
existing long-token fallback behaviour applies.

Parenthesized inline citations such as `pattern([1](url))` are also treated as
unbreakable units, keeping the citation link and its surrounding parentheses
together during wrapping.

When an inline code span is split across two or more soft-wrapped source lines,
`--wrap` first joins the continuation lines into a single span before applying
the line-length limit. When the joined span fits, the remainder of the
paragraph is greedily reflowed during the same pass, including later
continuation lines in a list item. Running `--wrap` again therefore produces no
further changes.

Thematic breaks act as block boundaries. A line of three or more `-`, `*`, or
`_` characters is passed through on its own line and never absorbed into the
surrounding paragraph, with or without `--breaks`. This includes spaced runs
such as `- - -` and the seventy-underscore line that `--breaks` writes. A table
separator row such as `| --- | --- |` still contains pipes and is reflowed with
its table rather than treated as a break.

Setext headings pass through `--wrap` whole. A line of paragraph text directly
above an underline of `=` or `-` characters is a heading, so both lines are
emitted unchanged: the heading text is not wrapped, as ATX heading text is not,
and the underline is never joined to the heading or to a paragraph directly
below it. `--breaks` likewise leaves a `---` underline alone, because it is not
a thematic break. `--headings` still converts the pair to an ATX heading when
it is passed.

```markdown
Arc Gambit
==========

What is it?
-----------
```

Both headings above come out of `--wrap --breaks` exactly as written.

When the first line of a prefixed block spills past the target width, the
wrapper keeps that block open so its continuation and lazy continuation lines
reflow with the tail in the same pass rather than being joined to it on a later
run. The prefixed forms are list items, task items, ordered items, blockquotes,
and footnote definitions. Folding only happens when the tail would reparse as
paragraph text, so a tail indented by four or more columns (indented code), a
tail that repeats its blockquote marker, and a footnote definition tail stay
separate blocks. The formatter therefore reaches its final form in one pass, so
a second run makes no further changes.

The wrapper never introduces a new line break inside an inline-code span. When
joining the span would exceed the configured width and each authored line
already fits, however, it may retain the authored boundaries inside that span.
Markdown renders those retained soft breaks as spaces, while the physical lines
remain within the limit. These rules apply in all prefixed contexts — bulleted
lists, ordered lists, blockquotes, and footnote definitions — as well as in
plain paragraphs.

An inline code span may itself contain backslash-escaped backticks — for example
`` `pass \`--file\` to the tool` ``. `--wrap` keeps the whole span, including
its escaped inner backticks, opaque to ordinary line fitting. It does not
introduce a split inside the span, and the escaped backticks are preserved
verbatim; an already conforming authored boundary may still be retained under
the overlong-span rule above.

For list items, deferred inline code continuations use continuation indentation
rather than repeating the original list marker. This prevents a wrapped
checklist item from being reformatted as several independent checklist entries.

Ambiguous close-and-reopen patterns are preserved verbatim, so the formatter
does not introduce Markdownlint MD038 spacing violations or change the intended
code-span boundaries.

When `--wrap` is combined with `--renumber`, ordered list item boundaries are
preserved even when a list item contains a long inline code span. The wrapper
may leave the span on its existing continuation line, but it does not split a
single list item into new numbered steps or strand code-span fragments as
separate list items.

Ordered-list renumbering runs before wrapping. Continuation indentation is
therefore measured from the final marker width, including when renumbering
changes a marker from one digit to two, such as `9.` to `10.`.

A heading or thematic break ends every ordered list whose current item it is
not indented into. One indented to an item's content column, which is three
spaces under `1.`, belongs to that item, and the list keeps counting past it.
One at column 0, or indented less than the content column, ends the list, and
the next list restarts at one. The content column is measured on the renumbered
marker, so a second pass reaches the same result.

Renumbering restarts at one wherever the list ends. The rule for a heading or
thematic break above applies to those two blocks. Any other block ends the
lists whose item it is not indented into, judged by the same content column:
after a blank line a paragraph, a fenced code block, a table, a block quote, an
HTML block or a bullet list ends the list. A block that can interrupt a
paragraph ends it even without the blank line: a fence, a block quote, a bullet
item with text after its marker, or an HTML block of the kinds CommonMark lets
interrupt a paragraph (comments, `<script>`, `<pre>`, `<div>` and the other
block-level tags). An empty bullet, a bullet whose marker is followed by a
non-breaking space, and an inline tag such as `<span>` are paragraph text and
leave the list open. A block indented to the content column belongs to the
item, so the list keeps counting past it.

Renumbering never changes whether a line is a list item. Only a list starting
at 1 can interrupt a paragraph, so a line such as `12. Evidence` directly below
paragraph text continues that paragraph and is left exactly as written.

When a footnote reference immediately follows an inline code span or Markdown
link without intervening whitespace—for example `` `code`.[^ref] `` or
`[text](url).[^ref]`—the reference stays on the same line as the preceding
punctuation during wrapping. The same rule applies when opening punctuation is
coupled to the span, such as `` (`code`).[^ref] ``.

Inline GFM footnote references that immediately follow sentence punctuation are
also kept attached as unbreakable units. For example, `Sentence.[^ref]`,
`Sentence,[^ref]`, `Sentence?[^ref]`, and `Sentence"[^ref]` remain attached
during wrapping, and previously split paragraph text such as `Sentence. [^ref]`
or `Sentence.` followed by `[^ref]` is normalized back to `Sentence.[^ref]`.
Footnote definition lines such as `[^ref]: note text` remain definitions and
are not joined to preceding prose.

Opening brackets and other opening punctuation (`(`, `[`, and CJK openers such
as `（` and `「`) that immediately precede an inline code span or Markdown link
stay coupled to that span during wrapping. This prevents a lone opener from
being stranded at the end of a line before the code or link that follows it.

A bare numeric bracket reference such as `[1]` or `[12]` is likewise
unbreakable under `--wrap`: the opening bracket is never left stranded at the
end of a line, the reference moves as a unit, and trailing punctuation after
the closing bracket stays attached. The same rule applies when the reference
immediately follows an inline code span. Only ASCII digits qualify, so a short
alphabetic label such as `[a]` remains ordinary breakable prose.

Inflectional affixes and possessives that appear immediately after a closing
inline code fence — for example `` `VarGuard`s ``, `` `class`'s ``,
`` `fetch`ed ``, or `` `run`ning `` — are kept on the same line as the code
span during wrapping. The tokenizer treats the backtick fence together with its
directly attached suffix as a single unbreakable unit, so no line break is ever
inserted between the closing backtick and the following letters.

An unspaced token immediately before an inline code span — for example
`` **bold**`code` ``, `` pre-`LLMPort` ``, or `` (API-`Foo`) `` — remains on
the same line as the span during wrapping. The complete run moves together, so
the next formatting pass cannot turn a wrap boundary into a space. This also
covers Unicode text such as `` pré-`code` `` or `` 字-`code` ``. Trailing
hyphen compounds such as `` `code`-style `` continue to be absorbed by the
tokenizer at the closing fence.

When a Markdown link or inline code span is followed by trailing punctuation,
such as a full stop or comma, `mdtablefix` keeps that punctuation attached to
the same wrapped unit. It does not leave the punctuation orphaned on a line by
itself after wrapping.

Blockquote prefixes (`>`) are parsed before their inner content at every
nesting depth, including compact (`>>`) and spaced (`> >`) forms. Fenced code
blocks, inline code spans, task-list item markers (`- [ ]`, `- [x]`), ordinary
list markers, and footnote definition labels (`[^n]:`) therefore retain their
usual meaning inside blockquotes. Wrapped prose repeats the complete blockquote
prefix. For a list inside a blockquote, continuations repeat the blockquote
portion and replace only the list marker with an alignment indent.

Fenced code blocks, HTML blocks, indented code blocks (four or more leading
spaces or a leading tab), and table rows are passed through unchanged. Wrapping
is applied only to prose paragraphs and prefixed lines.

**Link reference definitions** — lines of the form `[label]: <URL>` or
`[label]: URL` (with an optional inline title) are left untouched by the reflow
pass. The definition line is preserved verbatim; when a valid standalone title
continuation line follows (a separate line containing only the title in quotes
or parentheses), that line is also preserved verbatim. Collapsed definitions
that place the label on one line and an indented destination on the next line
are also preserved, including the destination indentation:

```markdown
[users-guide]:
  docs/users-guide.md
```

The indented destination continuation is distinct from a standalone title
continuation. It must look like a link destination, so indented Markdown blocks
such as lists, blockquotes, and headings are still routed through normal block
wrapping.

Two trailing spaces at the end of a line produce a hard line break in rendered
Markdown. `mdtablefix --wrap` preserves those trailing spaces on the final
wrapped line, so hard-break semantics are not lost after reformatting. A line
break the wrapper makes itself never keeps trailing spaces, so a run of spaces
inside a paragraph cannot turn into a hard break.

`--wrap` breaks lines only where the source already has whitespace. Markdown
renders a soft line break as a space, so a break between characters that touch
in the source would add a space to the rendered text. A run such as
`([Python Packaging][4])`, `` `Mutex`/`MutexGuard` `` or `**`code`**` stays on
one line, even when that leaves the line longer than the target width.

A line ending in a backslash is also a Markdown hard break. Because the
backslash is content, it stays glued to the last word and is measured by the
wrap, so a wrapped line never exceeds the target width by the marker's column.
The two-space form is trimmed before measuring and re-applied after, which is
why it stays outside the fit.

Lines that consist entirely of whitespace — spaces, tabs, or any mixture — are
normalized to empty strings during wrapping. Such lines act as paragraph
boundaries and are never passed through with their original whitespace content,
so the output uses a single uniform separator between paragraphs regardless of
the input's incidental indentation.

When computing the indentation width for continuation lines in prefixed
contexts (blockquotes, lists, and footnote definitions), `mdtablefix` measures
the prefix using Unicode display width (`UnicodeWidthStr::width`) rather than
byte or character count. Continuation lines therefore stay correctly aligned
when the prefix contains full-width characters such as ideographic spaces or
CJK punctuation.

## Line endings

`mdtablefix` preserves the line-ending style of the document it formats. It
counts carriage return and line feed (CRLF) (`\r\n`) and lone line feed (`\n`)
endings in the input and terminates every output line with whichever style
holds the strict majority. A file authored with Windows line endings therefore
stays CRLF, and a file authored with Unix line endings stays LF; formatting
never converts a consistently ended file to the other style.

When the two styles occur equally often, and when a non-empty input contains no
line ending at all, `mdtablefix` emits LF. That tie-break is deterministic: it
does not depend on which style appears first.

Detection covers the whole document, including fenced code blocks. A document
whose endings are predominantly CRLF is emitted entirely as CRLF, so a code
sample authored with LF endings inside such a document is rewritten to CRLF.

Standard input is treated the same way: the style detected on standard input
selects the endings written to standard output. Empty standard input still
prints a single line ending, as it always has, while an empty file still
produces empty output.

## Heading conversion

Pass `--headings` to convert Setext headings into ATX headings. A Setext
heading is a paragraph line followed by an underline of three or more identical
`=` or `-` characters; the pair becomes one ATX line, `#` for an `=` underline
and `##` for a `-` underline. The flag is off unless it is passed and is not
part of the `make fmt` flag set.

A candidate line is converted only when it is paragraph text. A line that is
already a Markdown block start keeps its underline, so the line below it
survives: an ATX heading, a thematic break, a list item, a blockquote, a
footnote or link reference definition, a markdownlint directive, a fenced-code
marker, or a table row.

A table delimiter row is refused too. It is table syntax rather than paragraph
text, so the `---` beneath it is a thematic break and not an underline, and the
table above it keeps its alignment row. A line beginning with `|` is table
syntax as well, so `| Title` above `---` is not converted and the `---` stays a
thematic break.

Indentation and blockquote markers shared by the heading and its underline are
preserved, so `> Title` above `> -----` becomes `> ## Title`. The two lines may
use different indentation of up to three spaces, provided they remain at the
same blockquote depth.

A candidate indented by four or more columns, or one inside a blockquote and
indented four or more columns after the marker, is an indented code block: it
is left untouched, as is the line beneath it. Three columns or fewer still
convert. Tabs count as four columns.

## HTML table conversion

`mdtablefix` converts `<table>…</table>` blocks that span multiple lines and
carry leading indentation into Markdown pipe tables. The leading indentation is
preserved on every emitted row, so the converted table sits at the same
indentation level as the original HTML. Surrounding non-table lines at that
same indentation level are passed through unchanged. Nested `<table>` tags are
tracked by depth, so the buffered structure is converted only once the outermost
`</table>` is reached and never split into two separate conversions.

Nested tables become plain text in the enclosing cell. For example, adjacent
inner cells containing `red` and `blue` contribute `red blue` once. Earlier
versions could also repeat that text as separate rows and tables. Literal pipes
in cell text are escaped so that `B|C` stays in one column. If a backslash
immediately precedes a pipe, as in `B\|C`, conversion preserves the HTML block
to avoid losing the backslash or splitting the cell.

Conversion preserves the original HTML block if its source exceeds 8 MiB
(including joining newlines), a generated table exceeds 8 MiB before reflow,
the parsed document including template contents exceeds 262,144 nodes or 128
levels including the document root, or a table's conservative layout estimate
plus earlier converted rows exceeds 64 MiB including indentation and excluding
line endings. These limits apply separately to each block. When the source
exceeds the limit, conversion passes through the rest of the block, including
nested tables. Later formatting passes can still change the preserved lines.

## Fence normalization

Pass `--fences` to normalize fenced code blocks before later processing. Safe
outer fences are compressed to three backticks, which keeps simple code blocks
consistent before later formatting steps run. Indentation and any language
identifiers are preserved.

Outer delimiters are compressed only when doing so is structurally safe. If
normalization would turn an inner literal fence into a structural close, the
outer fence is kept, so the inner content remains literal. Preservation applies
when the inner fence uses the same marker character as the outer fence, or when
a tilde outer fence wraps a literal inner backtick fence.

When the document ends inside an unclosed fence, `--fences` still normalizes
the opening marker, under the same preserved-delimiter rule: the marker's own
run length is kept whenever compressing it to three backticks would make a
fence-shaped line inside the block structural. Every interior line is emitted
verbatim, so fence-shaped content inside an unclosed block is never rewritten.

A fence closes only on a bare marker line (`` ``` `` or `~~~`) optionally
followed by ASCII spaces or tabs. A same-marker line that also carries an info
string — trailing non-whitespace text — is literal content rather than a
closing fence, per CommonMark. This keeps pipe lines and other content inside
such blocks verbatim.

If a language specifier starts a block, either at the start of the file or
immediately after a blank line, and appears before the next unlabelled opening
fence with only blank lines in between, `mdtablefix` attaches it to that fence
and drops the blank lines when attachment succeeds. Specifiers that follow
prose or other content are intentionally not attached. If no suitable fence
follows, the specifier line and any intervening blank lines are left unchanged,
preserving document spacing. Orphan-specifier attachment only happens when the
identifier line starts a block and both the identifier line and the target
fence are outside any already-open fenced block.

A thematic break is never attached as a specifier, even though a run of
underscores or hyphens matches the specifier pattern. The break line and the
blank lines after it are preserved, so a break directly above a code fence is
not merged into that fence on a later pass.

Before:

`````markdown
````markdown
```rust
fn main() {}
```
````
`````

After running `mdtablefix --fences`:

`````markdown
````markdown
```rust
fn main() {}
```
````
`````

Before:

````markdown
```rust
fn main() {}
```
````

After running `mdtablefix --fences`:

````markdown
```rust
fn main() {}
```
````

## In-place editing

Pass `--in-place` to rewrite each selected file with the formatted result. The
formatted output is written to a temporary file in the same directory as the
target and then renamed over it, so the replacement is atomic on POSIX
filesystems: a reader sees either the whole original file or the whole
replacement, never a partial write. When the run fails before the rename — a
full disk, a permission error, or a declined target — the original file is left
byte-identical and any temporary file is removed on a best-effort basis, so the
run can be retried safely. A run killed abruptly, by `SIGKILL` or a power loss,
can leave a stale temporary file beside the target; the original is still
intact, and the next run retries past the stale name rather than reusing it.
Stale files are named `<target>.mdtablefix-<pid>-<n>.tmp`. Delete them once no
run is in progress.

When an in-place rewrite fails, `mdtablefix` reports the full error chain on
standard error: first the file context, naming the path as the run knows it —
the path as given on the command line, or the relative path Git reported for a
`--git` run — then the underlying cause beneath a `Caused by:` heading. Every
failing file is reported this way, and the run then exits with a non-zero
status. Scripts that match exact standard-error text should expect the chain
and its multi-line form; matching the file name or the cause is more robust.

The original file mode is preserved. On Unix, the temporary file is requested
with mode `0600` at creation, before any document bytes are written. The
process's umask may remove permissions from that mode, but cannot grant group
or other access. After the contents are written and synced, the original mode
is applied through the still-open file handle before rename, so a file with mode
`0640` still has mode `0640` afterwards. Because the replacement is a rename,
it needs write permission on the containing directory rather than on the file
itself, so a read-only file in a writable directory is replaced successfully,
and the replacement takes over the read-only state rather than losing it.

On Windows, temporary-file creation uses the security descriptor inherited from
the containing directory. The replacement does not install an owner-only access
control list. The target's read-only attribute is applied to the temporary file
before the rename.

Windows needs one step more than that. There, read-only is a file attribute,
`FILE_ATTRIBUTE_READONLY`, and the rename cannot replace a destination that
carries it. `mdtablefix` therefore clears that attribute on the destination
through its directory capability immediately before the rename. The temporary
file still carries the original read-only attribute, so the file that takes
over the target's name is read-only as soon as the rename lands. If the swap
does not complete, the original attribute is put back on a best-effort basis: a
run interrupted between those two steps, or a restoration that itself fails,
can leave the target's read-only attribute cleared. The contents are
unaffected, because a swap that does not complete leaves the original file
byte-identical.

Symbolic links are declined rather than replaced. The read follows the link,
but the rename swaps the link entry itself, which would turn the symlink into a
regular file while leaving the real file untouched. The run reports the
declined link on standard error; rewrite the link's target directly instead. A
link whose target resolves outside the file's directory is refused by the
directory capability before the rewrite begins.

Two limitations apply. On Windows the replacement can fail if another process
holds the destination open without delete sharing, because the rename cannot
displace an open handle. Atomicity is also not durability: the new contents are
flushed to storage before the rename, but the rename itself is not, so a power
loss immediately afterwards can revert the directory entry to the original file.

## Library API notes

### Stream formatting

`process_stream` reflows tables and wraps paragraphs using the default options;
it does not enable ordered-list renumbering implicitly. Library callers that
want renumbering must use `process_stream_opts` with `Options::renumber` set to
`true`. The command-line `--renumber` flag opts into the same option.

### Canonical table model

`mdtablefix::table::canonical` provides a separate normalized table model for
library callers who need to inspect or render Markdown table rows. Its `Table`
stores content rows and one `Align` value per column. Source delimiter widths
are not retained. `canonical_render` and `canonical_parse` round-trip
well-formed tables. They require at least one row and one column, equal row
lengths and one alignment per column. Cells exclude carriage returns, line
feeds and outer ASCII spaces. Parsing expects the alignment delimiter on the
second line and returns `None` for input outside that model.

```rust
use mdtablefix::table::canonical::{
    canonical_parse, canonical_render, canonical_repair, Align, Table,
};

let table = Table {
    rows: vec![
        vec!["Name".to_string(), "Value".to_string()],
        vec!["alpha".to_string(), "1 | 2".to_string()],
    ],
    align: vec![Align::Left, Align::Right],
};
let lines = canonical_render(&table);
assert_eq!(
    canonical_parse(&lines),
    Some(table),
    "canonical rendering must parse back to the same table",
);

let ragged = ["| Name | Value |", "| :--- | ---: |", "| alpha |"].map(String::from);
let repaired = canonical_repair(&ragged);
assert_eq!(repaired.rows[1], ["alpha", ""], "repair pads the short row");
assert_eq!(
    canonical_parse(&canonical_render(&repaired)),
    Some(repaired),
    "the repaired table also round-trips",
);
```

`canonical_repair` accepts malformed lines and returns a well-formed `Table`,
but its recovery policy does not guarantee that the result matches the caller’s
intended content. `display_width` measures the display width of the whole
string in columns. This canonical API does not change the production reflow
pipeline or its output.

### Atomic in-place rewrites

`rewrite(path)` and `rewrite_no_wrap(path)` give library callers the same
guarantee as `--in-place`: the replacement is written to a temporary file
beside the target, flushed, and renamed over it, with the original file mode
preserved. On Unix, the temporary file is requested with owner-only mode
`0600`, and the target's mode is applied through its open handle after the
contents are synced and before the rename. On Windows, temporary-file access
follows the containing directory's inherited security descriptor. The
destination's `FILE_ATTRIBUTE_READONLY` blocks the rename outright. That
attribute is cleared immediately before the rename and put back if the swap
does not complete. Symbolic links are declined, as described in
[In-place editing](#in-place-editing).

Callers that already hold a `cap_std::fs_utf8::Dir` capability can use
`mdtablefix::io::replace_file(directory, path, contents)` instead. It performs
the same temporary-file-and-rename sequence relative to the supplied directory,
so no ambient filesystem access is needed. A caller that has just read the
target can condition the replacement on that reading with
`replace_file_if_unchanged(directory, path, expected, contents)`, which writes
as `replace_file` does, but reads the target back immediately before the rename
and replaces it only while the target still holds `expected`. An `Ok(false)`
return means the target was left exactly as it was and the temporary file was
removed, and a target that cannot be read back at all is an error. The
conditional entry point is not a true compare-and-swap, but every window before
the rename is closed. The CLI and the two path helpers all call the conditional
form, so the sequence has one implementation.

### Replacement metrics

The library emits six metrics for its replacement path: five counters and one
histogram. It installs no recorder or subscriber of its own; a host application
installs one to collect these metrics, and a host that installs none sees no
behavioural change.

- `mdtablefix_io_replace_total` — replacements attempted, labelled by
  `outcome` (`success`, `unchanged`, or `failure`).
- `mdtablefix_io_replace_duration_seconds` — histogram of replacement
  durations in seconds, labelled by `outcome`.
- `mdtablefix_io_temporary_name_collisions_total` — candidate temporary names
  rejected because they were already taken.
- `mdtablefix_io_temporary_name_exhausted_total` — replacements abandoned
  because every candidate temporary name was taken.
- `mdtablefix_io_temporary_cleanup_failures_total` — temporary files a failed
  replacement could not remove.
- `mdtablefix_io_symlink_declined_total` — symbolic-link targets declined with
  `InvalidInput` rather than replaced.

Cleanup is best effort, so the caller still sees the failure that prompted it;
the cleanup counter is the only signal that a stale temporary file was left
beside the target. No temporary file is created for a declined link.

Metric names are stable, and labels are bounded: `outcome` is the only label
key, carried only by the two replacement metrics above. No path, file name, or
error text is ever used as a label, so a recorder's cardinality stays bounded.

### Wrapping metrics

`wrap_text` emits two metrics, so a host can see how much of a run the wrapping
path accounts for. It installs no recorder of its own, like the replacement
path, and a host that installs none sees no behavioural change.

- `mdtablefix_wrap_total` — wrapping invocations, labelled by `outcome`
  (`reflowed` or `unchanged`).
- `mdtablefix_wrap_duration_seconds` — histogram of one wrapping invocation's
  duration in seconds, labelled by `outcome`.

`reflowed` means the wrapping changed at least one line; `unchanged` means it
returned the text as it found it. Neither label is derived from document text,
so the cardinality stays bounded.

### Inline-wrapping tracing events

Inline paragraph wrapping emits `tracing` events at `debug` and `trace` levels
when the host application installs a subscriber. The library installs none of
its own, so a host that installs nothing sees no behavioural change.

Every field on these events is content-free scalar metadata: counts, byte
offsets, boolean flags, and stable category names. No document text — link
URLs, footnote labels, or token text — ever reaches a subscriber.

This is a deliberate narrowing. The `fragment classified` event previously
carried a `token` field holding a truncated, up-to-80-byte snippet of the
actual document text, plus a `truncated` flag. Both are gone, and a new
`token_length` field gives the token's character count, so document text no
longer reaches a subscriber through this event. The `kind` field, which reports
the computed classification, is unchanged. A consumer that was reading `token=`
from these logs must change: no replacement snippet of document content is
available, only the count, and there is no replacement for the truncation flag.

See [Observability](developers-guide.md#observability) in the developer's guide
for the full event and field reference; this section does not repeat it. The
[0.7.0 migration guide](v0-7-0-migration-guide.md) covers the consumer-visible
change and the action a log consumer must take.

### `format_breaks` return type

`format_breaks` returns `Vec<Cow<'_, str>>` rather than `Vec<String>`. Lines
that are not thematic breaks are returned as `Cow::Borrowed` slices into the
input, avoiding heap allocations for unchanged content. Synthesized
thematic-break lines without a blockquote prefix are also `Cow::Borrowed`,
borrowing from a shared static buffer. Quoted thematic breaks retain their
quote prefix and are returned as `Cow::Owned`.

Callers that need owned `String` values must call `.into_owned()`:

<!-- markdownlint-disable-next-line MD046 -->
```rust
use mdtablefix::format_breaks;

let lines = vec!["some text".to_string(), "---".to_string()];
let owned: Vec<String> = format_breaks(&lines)
    .into_iter()
    .map(|c| c.into_owned())
    .collect();
```

### Footnote stages

The crate root re-exports `convert_footnotes`, the whole-document convenience
form. It runs three public stages in order:
`footnotes::convert_inline_footnotes`, then
`footnotes::renumber_footnote_labels`, then
`footnotes::convert_footnote_definitions`. Callers that interleave passes of
their own run the first two ahead of any pass that lays text out, and the third
once the block structure and the layout have settled. See
[footnote conversion](#footnote-conversion) for why the order is forced.

### Line-ending helpers

`LineEnding` is the closed set of terminators the formatter emits.
`LineEnding::Lf` is `\n` and `LineEnding::Crlf` is `\r\n`. The `const fn`
`LineEnding::as_str` returns the characters written between lines.

`detect_line_ending(text) -> LineEnding` selects the style holding the strict
majority of the text's line endings. CRLF pairs are counted first and
subtracted from the line-feed count to obtain the lone line feeds; CRLF wins
only when it strictly outnumbers lone line feeds. An exact tie, and a non-empty
input with no line endings at all, select `LineEnding::Lf`. Only CRLF and lone
LF are recognized: a lone carriage return is content, matching the `str::lines`
split.

`count_line_endings(text) -> LineEndingCounts` returns the selection together
with the counts that decided it. `LineEndingCounts::ending` is the selected
style, `crlf_count` counts CRLF pairs, and `lone_lf_count` counts lone line
feeds, so a caller that reports or acts on the vote does not restate the
counting rule.

The boundaries that act on the decision (`rewrite`, `rewrite_no_wrap`, and the
CLI's file and standard-input boundaries) each emit one `debug` event,
`selected the majority line ending`, with the fields `operation`, `path`,
`crlf_count`, `lone_lf_count`, and `selected_ending`. The event is visible to
anyone who enables `debug` logging.

`serialize_lines(lines, ending) -> String` joins the processed lines with the
selected terminator and appends one further terminator, so a non-empty result
always ends with a line ending; an empty slice yields an empty string.

See [Line endings](#line-endings) for the user-facing behaviour.

<!-- markdownlint-disable-next-line MD046 -->
```rust
use mdtablefix::{
    LineEnding, count_line_endings, detect_line_ending, serialize_lines,
};

let counts = count_line_endings("alpha\r\nbeta\r\ngamma\n");
assert_eq!(counts.ending, LineEnding::Crlf);
assert_eq!(counts.crlf_count, 2);
assert_eq!(counts.lone_lf_count, 1);

let ending = detect_line_ending("alpha\r\nbeta\r\n");
assert_eq!(ending, LineEnding::Crlf);

let lines = vec!["| A |".to_string(), "| 1 |".to_string()];
assert_eq!(serialize_lines(&lines, ending), "| A |\r\n| 1 |\r\n");
assert!(serialize_lines(&[], ending).is_empty());
```

### Reporting: line deltas and unified diffs

`mdtablefix::report` is the pure half of `--check` and `--diff`. Nothing in it
opens a path, chooses an output stream, or defines an error type: it counts
what changed and renders it into a writer the caller supplies, so a library
caller produces exactly what the command line reports without restating the
counting rule.

`LineDelta::between(original, formatted)` counts the lines that turning
`original` into `formatted` would insert and delete. A modified line counts as
one insertion and one deletion, matching `git diff --numstat`, and the counts
are read back with `insertions()`, `deletions()`, and `has_changes()`. The
count comes from the same tokenizer that renders the diff, so the two cannot
disagree about where a line ends. Callers compare bytes first: equal texts need
no diff work, and `between` is not written to be called on them.

`render_report_line(display_path, delta)` renders `--check`'s one-line form,
for example `docs/a.md +12 -8`. Consumers parse it by taking the final two
whitespace-separated fields as the counts and everything before them as the
path, as [Reading a report line](#reading-a-report-line) describes.
`render_summary(changed, unchanged, errored)` renders the trailing summary, for
example `2 files would be reformatted, 1 file left unchanged.`; it belongs on
standard error, so standard output stays a machine contract.

`write_unified_diff(out, display_path, original, formatted, options)` streams
`--diff`'s output to any `io::Write`. Both headers name `display_path` with
directory separators normalized to `/` and carry no timestamps, so the same
input renders the same bytes on every platform. The
`\ No newline at end of file` marker is preserved, and can only appear on the
`-` side because the formatter always terminates the lines it emits. Output is
never colourized. `DiffOptions` fixes the context radius and the line count
above which rendering switches from Myers to Patience, so diffing a very large
file stays bounded without a wall-clock cut-off.

`FileReport` is one file's analysis as a value — its display path, whether the
formatter would change it, and its `LineDelta` — so a caller can render or
aggregate it rather than parsing rendered text back apart.

<!-- markdownlint-disable-next-line MD046 -->
```rust
use camino::Utf8Path;
use mdtablefix::report::{
    DiffOptions, LineDelta, render_report_line, write_unified_diff,
};

let original = "|A|B|\n";
let formatted = "| A | B |\n";

let delta = LineDelta::between(original, formatted);
assert_eq!((delta.insertions(), delta.deletions()), (1, 1));
assert!(delta.has_changes());
assert_eq!(
    render_report_line(Utf8Path::new("ragged.md"), delta),
    "ragged.md +1 -1"
);

let options = DiffOptions {
    context_radius: 3,
    patience_threshold: 1000,
};
let mut diff = Vec::new();
write_unified_diff(
    &mut diff,
    Utf8Path::new("ragged.md"),
    original,
    formatted,
    options,
)
.expect("writing to a Vec cannot fail");
assert_eq!(
    String::from_utf8(diff).expect("the diff is UTF-8"),
    "--- ragged.md\n+++ ragged.md\n@@ -1 +1 @@\n-|A|B|\n+| A | B |\n"
);
```

### Byte-order marks and the document boundary

`mdtablefix::io::SourceDocument` binds a document's boundary concerns to the
text they were read from. A byte-order mark and the line-ending style are
boundary concerns rather than content concerns: both are split off before
formatting and restored afterwards, so every content transform sees the same
lines however the file was authored, and a Windows-authored file is not
silently rewritten to line feeds.

`SourceDocument::parse(content)` strips one leading `U+FEFF` and counts the
line endings of what remains. Splitting the mark off matters beyond fidelity:
left attached to the first line it defeats every content transform, which would
make `--check` report a ragged file as clean. Counting over the body rather
than over the whole input is deliberate — the mark is not a line ending, and on
a document that is only a mark it would otherwise be the sole reason a majority
existed.

`body()` borrows that text: the mark gone, the endings intact. It is what a
content transform is given. `counts()` returns the `LineEndingCounts` that
decided the style, and `ending()` returns the selection alone, so a caller that
reports the vote and a caller that only needs the terminator read the same
answer.

`render(lines)` writes `lines` back with the mark and the selected terminator.
It is a method rather than a free function so a caller cannot render one
document's lines with another document's style. An empty slice renders the mark
alone, or nothing when the document had none, so a document that formats to no
lines stays byte-identical to its input: `--check` remains a fixed point and
`--in-place` cannot destroy the mark.

<!-- markdownlint-disable-next-line MD046 -->
```rust
use mdtablefix::io::SourceDocument;

let document = SourceDocument::parse("\u{FEFF}|A|B|\r\n|1|2|\r\n");
assert_eq!(document.body(), "|A|B|\r\n|1|2|\r\n");
assert_eq!(document.ending().as_str(), "\r\n");
assert_eq!(document.counts().crlf_count, 2);

let formatted = ["| A   | B   |".to_string(), "| --- | --- |".to_string()];
assert_eq!(
    document.render(&formatted),
    "\u{FEFF}| A   | B   |\r\n| --- | --- |\r\n"
);

// A document that formats to no lines renders as nothing, not as a bare
// terminator, so a mark-only document survives unchanged.
assert!(SourceDocument::parse("").render(&[]).is_empty());
```

### Batch fence classification

`mdtablefix::wrap::{classify_regions, Region}` is the batch counterpart of the
streaming `FenceTracker`. A caller that holds a whole document passes its lines
to `classify_regions` and receives one `Region` per input line, in order. The
accepted input is any iterator of string-like items — `&[&str]`, `&[String]`,
or an iterator of either — and each line is read as the document spells it,
blockquote prefix and fence marker included. A line is `Region::Delim` when it
opens or closes a fence, `Region::Literal` when it is content a fence holds
verbatim, and `Region::Prose` when it is ordinary Markdown outside any fence. A
pass may rewrite a payload line only while it is `Region::Prose`, and
`Region::Literal` is never rewritten. Delimiter-aware passes are the one
exception to that rule: `--fences` may respell a `Region::Delim` line, as
described under [Fence normalization](#fence-normalization). This is the same
classification the wrapping pipeline and the `--fences` pass derive from the
tracker, so the three cannot disagree about which lines are code.

See [Fence normalization](#fence-normalization) for the `--fences` behaviour.

<!-- markdownlint-disable-next-line MD046 -->
```rust
use mdtablefix::wrap::{Region, classify_regions};

let lines = ["````", "```", "literal", "````"];
assert_eq!(
    classify_regions(&lines),
    vec![
        Region::Delim,
        Region::Literal,
        Region::Literal,
        Region::Delim
    ],
);
```

Here the opener is four backticks, so the interior three-backtick line is too
short to close it and stays literal. The final line matches the opener and is
the closing delimiter.

### Build standard

Development builds (`make test`, `make lint`, `make typecheck` and the debug
build) use the parallel `rustc` frontend (`-Zthreads=8`) and, on Linux, the
`mold` linker. Install `mold` before building on Linux: the configuration names
it, so a build without it fails at link time (on Debian or Ubuntu,
`sudo apt-get install mold`). macOS keeps its platform linker, because `mold`
ships for Linux only.

The flags live in `.cargo/config.toml`, but Cargo applies exactly one
`rustflags` source and an assigned `RUSTFLAGS` replaces every configuration
source. The Makefile therefore restates the flags in each recipe and keeps any
`RUSTFLAGS` already in the environment, appending the standard flags after it.
Two builds are held out deliberately. The coverage build assigns its own flags,
because a measurement should not depend on the fast flags. `make release` keeps
the environment's `RUSTFLAGS` and names neither fast flag, so a shipped
artefact links with the platform linker. A bare `cargo build --release` takes
the configuration's flags unless `RUSTFLAGS` is assigned, for example
`RUSTFLAGS="" cargo build --release`.

Cranelift is not adopted; the developers' guide records the reason. See
[ADR 0013](adrs/0013-rust-build-standard.md) for the reasoning.
