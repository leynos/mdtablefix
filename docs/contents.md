# Documentation contents

- [Documentation contents](contents.md): Index for the repository
  documentation set.

## User and maintainer guides

- [User's guide](users-guide.md): Command-line usage, formatting behaviour,
  options, and examples for people using `mdtablefix`.
- [Migrating to 0.7.0](v0-7-0-migration-guide.md): Behaviour changes in the
  0.7.0 release and the actions they require.
- [Migrating to 0.6.0](v0-6-0-migration-guide.md): Behaviour changes in the
  0.6.0 release and the actions they require.
- [Developer's guide](developers-guide.md): Build, test, release,
  contribution, and maintainer workflows for the project.
- [Repository layout](repository-layout.md): Ownership boundaries and
  conventions for the repository tree.
- [Documentation style guide](documentation-style-guide.md): Markdown,
  spelling, document-type, and roadmap conventions used by this repository.
- [Release process](release-process.md): Release checklist and publication
  expectations.

## Design and architecture

- [Architecture](architecture.md): Current design for the Markdown parsing,
  wrapping, table reflow, and processing pipeline.
- [Verification ledger](verification.md): Proof claims, trusted boundaries,
  and result classes for maintainers reviewing verified formatter kernels.

## Decision records

- [Table reflow pipeline](adrs/0001-table-reflow-pipeline.md): Accepted
  decision covering the table parsing and rendering pipeline.
- [Textwrap wrapping engine](adrs/0002-textwrap-wrapping-engine.md): Accepted
  decision covering the adoption of `textwrap` for paragraph wrapping.
- [Treat prose dates as inline fragments](adrs/0003-date-sequences-as-inline-fragments.md):
  Accepted
- [Keep bespoke state machines explicit](adrs/0004-state-machine-abstractions.md):
  Accepted
- [Ellipsis literal-region protection](adrs/0005-ellipsis-literal-regions.md):
  Accepted decision covering links, URLs, and filesystem-like tokens.
- [Single-pass idempotence](adrs/0006-single-pass-idempotence.md): Accepted
  decision covering the fixed-point guarantee for the formatting pipeline.
- [Majority line-ending preservation](adrs/0007-line-ending-detection.md):
  Accepted decision covering how the formatter selects the output line-ending
  style.
- [Byte-order-mark preservation](adrs/0008-byte-order-mark-preservation.md):
  Accepted decision covering how a leading byte-order mark is split from the
  document body and restored on render.
- [Check and diff reporting](adrs/0009-check-and-diff-reporting.md): Accepted
  decision covering the read-only reporting modes, the shared assessment, and
  the exit-status contract.
- [Git file selection](adrs/0010-git-file-selection.md): Accepted decision
  covering `--git` selection through `git ls-files`, the conflict guard, and
  the alternatives rejected in its favour.
- [Verified normalization core](adrs/0011-verified-normalization-core.md):
  Accepted decision covering production-used Verus kernels and their ledger.
- [Environment seam taxonomy](adrs/0012-environment-seam-taxonomy.md): Accepted
  decision prohibiting ambient process-environment access and naming the
  injection shapes that replace it.
- [Configuration layering](adrs/0014-configuration-layering.md): Accepted
  decision adopting `ortho_config` v0.10.0 for the command-line interface's
  settings, file discovery, environment prefix, and precedence order.
- [Observer boundary for tracing](adrs/0015-observer-boundary-for-tracing.md):
  Accepted decision covering the `Observer` port and `TracingObserver` adapter
  for inline-wrapping domain diagnostics.
- [Keep unspaced inline syntax seams atomic](adrs/0016-unspaced-inline-seams.md):
  Accepted decision coupling any unspaced token before an inline code span, in
  place of the hyphen-prefix predicate.

## Reference material

- [Rust build standard](adrs/0013-rust-build-standard.md): Accepted decision to
  build with the parallel frontend and mold while coverage and release stay off
  them.
- [Rust doctest dry guide](rust-doctest-dry-guide.md): Guidance for writing
  Rust documentation tests that avoid brittle or misleading examples.
- [Rust testing with rstest fixtures](rust-testing-with-rstest-fixtures.md):
  Reference for the fixture and parameterization patterns used in tests.
- [Whitaker user's guide](whitaker-users-guide.md): Imported reference for
  Whitaker lints, including path-level `no_std_fs_operations` exclusions.
- [Trailing spaces](trailing-spaces.md): Notes on preserving Markdown hard line
  breaks and other trailing-space-sensitive content.
- [rstest-bdd user's guide](rstest-bdd-users-guide.md): Vendored guide to the
  `rstest-bdd` framework, whose scenarios drive the reporting tests.
- [`ortho_config` user's guide](ortho-config-users-guide.md): Vendored v0.12.0
  guide to the configuration framework the binary adopts.
- [Migrating `ortho_config` to v0.12.0](ortho-config-v0-12-0-migration-guide.md):
  Vendored v0.11.0-to-v0.12.0 migration guide.
- [Migrating `ortho_config` to v0.10.0](ortho-config-v0-10-0-migration-guide.md):
  Retained v0.9.0-to-v0.10.0 migration guide from the original adoption.
- [`ortho_config` provenance](ortho-config-provenance.md): Tags, commits,
  checksums, and relative-link mappings for the vendored guides, and how to
  re-sync them.

- [Reliable testing in Rust via dependency injection](reliable-testing-in-rust-via-dependency-injection.md):
  Vendored guide to making tests deterministic by injecting their dependencies.

The vendored guides keep upstream's relative links, so a `users-guide.md` link
inside one opens this repository's user's guide rather than the `ortho_config`
guide. The [provenance mapping](ortho-config-provenance.md) records the
intended targets; the vendored files stay byte-identical.

## Execution plans

- [CLI matrix testing](execplans/cli-matrix-testing.md): Plan for command-line
  matrix coverage.
- [Nested code block handling](execplans/issue-262-nested-code-block-handling.md):
  Plan for nested code block handling.
- [Code-block pipe lines](execplans/issue-373-code-block-pipe-line-trailing-pipe.md):
  Plan for stopping code-block pipe lines from gaining a trailing pipe.
- [Wrapping replacement](execplans/replace-bespoke-wrapping-with-textwrap-and-unicode-width.md):
  Plan for replacing bespoke wrapping internals with `textwrap` and
  `unicode-width`.
- [Parallel processing roadmap](execplans/parallel-processing-roadmap.md):
  Roadmap for parallel processing work.
- [YAML frontmatter](execplans/yaml-frontmatter.md): Plan for YAML
  frontmatter handling.
- [Check option](execplans/check-option.md): Plan for `--check`, `--diff`, the
  document boundary, and the exit-status contract.
- [Git option](execplans/git-option.md): Plan for `--git` file selection, its
  command-line surface, and the conflict guard.
- [State-machine abstractions roadmap](state-machine-abstractions-roadmap.md):
  Roadmap turning ADR 0004 into implementation work for the parser and wrapping
  state machines.
- [Fence transition kernel and normalization](execplans/issue-486-proof-fence-transition-kernel-and-lem-fence-normalization-preserves-regions.md):
  Plan for the fence transition kernel and the
  `LEM-FENCE-NORMALIZATION-PRESERVES-REGIONS` proof.
- [Adopting `ortho_config` v0.10.0](execplans/issue-666-adopt-ortho-config-v0-10-0-for-the-mdtablefix-cli.md):
  Plan for layered configuration in the command-line interface.
- [Migrating `ortho_config` to v0.12.0](execplans/issue-756-migrate-from-ortho-config-v0-11-0-to-v0-12-0.md):
  Plan for the v0.11.0-to-v0.12.0 dependency migration.

## Debugging records

- [Private-doc gate fixed-point debugging plan](debugging/debugging-plan-2026-09-14-private-doc-gate.md):
  Reproducibility record and hypothesis status for the fixed-point property
  failure observed during the #440 gate.
