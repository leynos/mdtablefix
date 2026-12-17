# Migrating to 0.7.0

This note covers the behaviour changes in the 0.7.0 release and the migration
actions they require. The first section is for consumers of the library who
read the structured `tracing` events the inline wrapper emits
([#309](https://github.com/leynos/mdtablefix/issues/309)); the second is for
any user who sets configuration through the environment.

## Content-free `fragment classified` event

- **What changed:** The inline wrapper no longer builds `tracing` events in its
  tokenizing and classification modules. Those modules emit borrowed domain
  events through an injected observer, and the adapter in
  `src/wrap/tracing_adapter.rs` translates them into the same `tracing` output.
  As part of that boundary the `fragment classified` event stopped carrying
  document text. Its `token` field held a truncated, up-to-80-byte snippet of
  the source, and its `truncated` flag reported whether the snippet had been
  cut. Both fields are gone. A new `token_length` field gives the token's
  character count. The `kind` field is unchanged: it already reported the
  computed fragment classification and still does.
- **Who is affected:** Any host application that installs a `tracing`
  subscriber and parses, matches, or indexes the `fragment classified` event by
  field name. Hosts that install no subscriber see no behavioural change, and
  rendered output is unchanged.
- **Migration action:** A consumer that read `token` must switch to
  `token_length`, which is a character count and not a replacement snippet.
  There is no replacement for `truncated`: the flag described whether the old
  snippet had been cut, and no snippet remains to cut. A consumer that keyed on
  `kind` needs no change. No replacement snippet of document content is
  available at any level: the boundary deliberately keeps document text out of
  tracing so diagnostics cannot disclose credentials or personal data. A
  consumer that needs the matched text must derive it from the document it
  supplied to the wrapper rather than from an event field.

The event's level, message, and every other field are unchanged, so a
subscriber that does not key on `token` or `truncated` needs no change.

## Environment conflicts are errors

- **What changed:** Configuration resolution now rejects an environment key
  set as both a plain value and a nested object, such as `MDTABLEFIX_WRAP` with
  `MDTABLEFIX_WRAP__INNER`. The diagnostic names the overlapping key:
  ``environment key `wrap` conflicts: found object and bool``. Previously the
  provider resolved the pair by enumeration order. The run exits `2` with the
  diagnostic on standard error and nothing on standard output, like the other
  configuration failures.
- **Who is affected:** A run that exported both shapes for the same key. The
  schema has no nested keys, so the child variable is almost always a typo.
- **Migration action:** Remove the unintended variable, or rename one side so
  the parent and the leaf no longer overlap. A run without such a pair is
  unchanged.

## Optional canonical table API

Library callers can use `mdtablefix::table::canonical` to parse, render and
repair normalized tables. Existing callers of `reflow_table` need no changes.
See the [canonical table model](users-guide.md#canonical-table-model) for
examples and the limits of the round-trip guarantee.
