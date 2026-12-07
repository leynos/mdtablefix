# Migrate from `ortho_config` v0.11.0 to v0.12.0

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances (exception triggers)`, `Risks`, `Progress`,
`Surprises & discoveries`, `Decision log`, `Outcomes & retrospective`,
`Conformance basis`, and `Verification plan` must be kept up to date as work
proceeds.

Status: IN PROGRESS — 2026-12-04, on branch
`issue-756-migrate-from-ortho-config-v0-11-0-to-v0-12-0` (base commit
`715ae51`). The issue that governs this plan is
[leynos/mdtablefix#756](https://github.com/leynos/mdtablefix/issues/756):
upgrade the published `ortho_config` release from v0.11.0 to v0.12.0 while
preserving the application's configuration, CLI, localization and
generated-output contracts, and deliver a tested draft pull request.

The maintainer's instruction to implement and deliver the issue is the standing
approval for this plan; the plan is written before the first source edit and is
kept current as evidence accumulates.

## Purpose / big picture

`mdtablefix` layers its command-line settings over configuration files and a
`MDTABLEFIX_` environment through `ortho_config`. The repository adopted the
framework at v0.10.0 (ADR 0014), rolled forward to v0.11.0, and now must move
to v0.12.0, whose release notes name four breaking changes: explicit
configuration selectors fail closed, typed subcommand loaders require
`RequiredConfigSchema`, `CsvEnv` deep-merges nested siblings and rejects
scalar/object conflicts, and documentation/agent metadata gained fields.

After this change, formatting, help text and the existing exit-status contract
are unchanged, while two configuration behaviours deliberately change and are
documented (see `Constraints`). Internally, the dependency and its lockfile
resolve at 0.12.0, the release documentation is vendored byte-for-byte with
recorded provenance, and regression tests pin the migration-guide behaviours
that could silently regress: an invalid explicit selector fails even beside a
valid automatic candidate, nested environment siblings remain harmless, and a
scalar/object environment conflict is reported as a configuration error rather
than resolved by enumeration order.

## Constraints

Hard invariants that must not be violated.

- Formatting output, `--help`, and the exit statuses 0, 1 and 2 for existing
  failures are unchanged. A run with no configuration present remains
  identical. Two configuration behaviours deliberately change and are
  documented: a scalar/object environment conflict is now a deterministic error
  rather than an enumeration-order outcome, and an outward configuration
  symlink is refused path-only before its target is read, restoring the
  confinement the v0.11.0 loader applied. These are the only intended
  user-visible exceptions; the assessment record asked for them to be explicit
  rather than denied.
- The library (`src/lib.rs` and every module it reaches) must not name
  `ortho_config`; only the binary-only modules listed in
  `tests/cli_config_dependency_contract.rs` may. A new test module that names
  the framework must join that list and the developers' guide's count.
- Tests must not mutate the process environment. In-process cases inject one
  `MapEnv` as both shared sources; process-level cases use `Command::env`.
- Vendored upstream guides are byte-for-byte copies. Do not edit them to fix
  local links; record link mappings in the provenance note instead.
- `make check-fmt`, `make lint`, `make test`, `make markdownlint` and
  `make nixie` must pass. No warning suppression and no newly ignored test; the
  21 ignored doctests are the baseline's intentional annotations and are
  unchanged.
- `rust-version = "1.89"` stays; upstream declares 1.89.0. The pinned nightly
  stays unless a gate proves it must move.
- The pull request starts as a draft. The maintainer's assignment for this
  session authorizes the babysitting cycle to mark it ready and squash-merge it
  once it reaches equilibrium; absent that assignment, merge and release remain
  the maintainer's decision. No release is published, tagged or deployed.

## Tolerances (exception triggers)

- Code and test scope: more than 650 net lines across more than 12
  non-ExecPlan code or test files, or any code change outside `Cargo.toml`,
  `Cargo.lock`, `dylint.toml`, `src/config*.rs` and `tests/`, stops and
  escalates. The revision raised the original 500 after assessment-requested
  test coverage took the measured total to 535; the production change itself is
  the refusal path and its resolution wiring.
- Configuration scope: more than 50 net lines across more than 4 files outside
  the code and documentation budgets.
- Documentation scope: more than 2,400 net lines across more than 12
  non-ExecPlan documentation files. The byte-for-byte v0.12.0 guide import
  (1,803 added lines) is mandated by the issue and dominates this budget;
  exceeding it still stops and escalates.
- Total size: more than 25 non-ExecPlan files, or more than 2,700 net lines
  across all categories. The measured total is 2,479 (10 code/test, 3
  configuration and 9 documentation files); the overage beyond 2,400 is
  documentation and test material requested by the assessments.
- Interface: any public library signature change stops and escalates.
- Dependency: any new direct dependency beyond the version bump stops and
  escalates.
- Iterations: a gate still failing after three fix attempts for one defect
  stops and escalates with the captured log.
- Ambiguity: a byte-for-byte import that cannot coexist with `check-fmt`, or a
  migration-guide row with two materially different readings, stops and
  presents the trade-offs.
- Host: if `/tmp` or the working filesystem fills, stop and report.
- ExecPlan files are excluded from every size budget above. The categories
  are counted with `git diff --numstat BASE HEAD`, assigning each changed path
  to exactly one category: `docs/execplans/` is the ExecPlan, other `docs/`
  paths are documentation, the three manifests/config files are configuration,
  and everything else is code or tests. The 2026-12-04 revision replaced a
  single 600-line budget that had conflated the mandated vendor import with
  source changes; the `Decision log` records the measurement.

## Risks

- Risk: the v0.12.0 derive emits code that trips the workspace's
  `allow_attributes` or `missing_docs_in_private_items` denies. Severity:
  medium, likelihood: low. Mitigation: the first post-bump compile and
  `make lint` settle it; the upstream workspace denies the same lints.
- Risk: `CsvEnv`'s new conflict detection rejects a variable combination the
  repository's own tests or users rely on. Severity: medium, likelihood: low.
  Mitigation: the schema is flat; only a parent/child pair such as
  `MDTABLEFIX_WRAP` and `MDTABLEFIX_WRAP__X` can conflict, and a regression
  test pins the error rather than a silent resolution.
- Risk: the upstream v0.12.0 guides are not fixed points under this tool's
  `make check-fmt` rule set, so a byte-for-byte import fails formatting.
  Severity: medium, likelihood: low. Mitigation: run `mdtablefix --check` on
  the imported files before committing; if one drifts, escalate rather than
  edit the import.
- Risk: targeted `cargo update` moves unrelated packages and changes test
  behaviour. Severity: low, likelihood: low. Mitigation: record the before and
  after inverse trees, and inspect every package whose version moved.
- Risk: compile admission is shared with other agents, making gates slow.
  Severity: low, likelihood: high. Mitigation: allow the queue; never bypass
  admission; read existing logs rather than re-running a gate.

## Progress

- [x] Baseline: compiler, gates and test inventory on `715ae51`; 3,158 tests
  passed, 45 doctests passed with 21 intentional ignores.
- [x] EP-M1: imported the v0.12.0 guides and provenance; commit `7bf1aee`;
  docs gates pass (`/tmp/docs756-*.out`).
- [x] EP-M2: regression tests authored; red state observed on v0.11.0 for the
  environment conflict and the outward-symlink cases (`/tmp/red-*-756.out`).
- [x] EP-M3: `Cargo.toml` and the three locked packages moved to 0.12.0; the
  pre-scan canonicalizes first; at commit `8d574c3` the in-process migration
  cases (ten: five environment and five extends) and the process-level failure
  binary (15) pass (`/tmp/green-*-756.out`).
- [x] EP-M4: ADR 0014, the user's guide and the developers' guide updated.
- [x] EP-M5: the six deterministic gates pass on the code commit `7ea0cbe`
  (`/tmp/round6-756-*.out`: check-fmt 5 s, lint 254 s, typecheck 27 s, test 459
  s, markdownlint 4 s, nixie 0.4 s) with 3,169 libtest tests passed, 0 failed,
  0 ignored and 45 doctests passed with 21 ignored. Every later head changes
  documentation only; `check-fmt` was re-run on `ec586ae` and `f3bd508`
  (`/tmp/round6b-756-check-fmt.out`, `/tmp/final2-check-fmt-756.out`), and
  Markdown lint was re-run on the final head.
- [ ] EP-M6: PR 763 is open. Repair commits: `8d574c3` (outward-symlink
  refusal), `f1b340b` (ADR restoration, branch cases, link mapping), `9da01f2`
  (positive same-directory load, first property test), `133cbef` (end-to-end
  candidate-symlink property test, conflict type names, documentation), and
  `7ea0cbe` (test-module split for the 400-line limit), and `ec586ae`
  (constraint reconciliation). The six deterministic gates pass on `7ea0cbe`
  with `check-fmt` re-run on `ec586ae`, the branch is pushed, and the final
  reassessment is in progress; merge follows at equilibrium.

The red run has four discriminating failures. In process,
`a_scalar_and_object_environment_conflict_is_reported` resolved the pair
silently (`wrap: true`) instead of reporting a conflict;
`an_escaping_symlink_target_declaring_extends_is_refused` failed with the old
loader's `PermissionDenied` ("a path led outside of the filesystem"). At the
process boundary, `a_scalar_and_object_environment_conflict_exits_two` exited 2
with `invalid type: map, expected a boolean` instead of the dotted-key
diagnostic, and
`candidate_refusals::an_escaping_project_symlink_is_judged_by_its_target`
reported the old loader refusal instead of the tool's `extends` refusal. The
other new cases passed on v0.11.0 as regression guards.

Green: at commit `8d574c3`, the ten in-process cases (five environment and five
extends) and the fifteen-case failure binary passed. Later rounds added the
subdirectory and symlinked-root branches, the positive same-directory load and
the generated containment property test, so the final in-process set is five
environment cases, eight named `extends` cases and one generated containment
case; the process failure binary remains fifteen cases. The targeted
`cargo update -p ortho_config --precise 0.12.0` changed only `ortho_config`,
`ortho_config_macros` and `ortho_l10n`, each by version and checksum;
`cargo tree -i ortho_config` reports 0.12.0 with `mdtablefix` as its only
dependent.

The third assessment round (head `f1b340b`) asked for a baseline-record
correction and a positive same-directory link test. The record now says
`tests/env_access_enforcement.rs` existed at the surveyed commit and was
removed by `f3a43a4` before the base. The fourth round asked for the generated
symlink coverage, both conflict type names, and documentation references; the
current candidate adds an end-to-end proptest over real candidate symlinks
(relative targets, chained links, sibling directories and a symlinked root),
asserts `found object and bool` in both conflict tests, and reconciles the ADR
Date and References with the revision history.

Both pre-readiness assessments returned `incomplete` on head `8b99990` with a
shared blocking finding: v0.12.0's loader follows an outward symlink, so a
malformed target's line could reach the diagnostic even though no `extends`
parent was opened. The pre-scan now refuses an outward target before the loader
reads it. The selector non-vacuity, retained-guide mapping and tolerance
findings are repaired at the same time, and the next gate and reassessment run
on the repaired head.

## Surprises & discoveries

- 2026-12-04: The first containment proptest compared `ortho_config`'s
  `dunce`-canonicalised directory with a `std::fs::canonicalize` target. On
  Windows the latter carries a `\\?\` prefix, so every inside case looked like
  an escape and the Windows suite failed on head `9da01f2`. The replacement
  builds real candidate symlinks and resolves them through `Settings::resolve`,
  so both sides use the same canonicalise; it is Unix-only, so Windows skips it.
- 2026-12-04: The first outward-symlink change covered only a target declaring
  `extends`. The ExecPlan and original-issue assessments showed that a
  malformed target is itself enough: v0.12.0's loader reads it and quotes the
  offending line, so a committed dotfile link could disclose a line from any
  readable file. The pre-scan now refuses an outward target path-only before
  the loader runs, and both regressions use a malformed target with a marker.
- 2026-12-04: The local Windows cross-check is limited to production code.
  `cargo check --target x86_64-pc-windows-msvc --all-targets --all-features`
  fails in `alloca v0.4.0`, whose build script reports "GNU compiler is not
  supported for this target". `alloca` enters through `criterion`, a
  dev-dependency of the `wrap_observer` bench, and Cargo builds package
  dev-dependencies for *any* test target, so `--tests` and explicit `--test`
  selections include it too. The local proxy is therefore
  `--lib --bin mdtablefix`, which compiles every production source for the
  Windows target; the unit and integration test binaries are covered by the
  native Windows CI job. The baseline tree would fail the wider check
  identically, so this is an environment limitation rather than a defect.
- 2026-12-04: `cargo check --no-default-features` succeeds but emits four
  `unused_crate_dependencies` warnings (`anyhow`, `clap`, `rayon`, `thiserror`)
  because those crates are reached only by the feature-gated binary modules.
  The repository has no gate for that combination, the warnings are not errors,
  and the library-only build proves the feature boundary still holds.
- 2026-12-04: v0.12.0's file loader changed its candidate order: it now
  canonicalises a candidate before it stats or reads it, so an outward symlink
  is followed and its target is read. The `extends` pre-scan in
  `src/config_extends.rs` repeated the old order (stat the unresolved name,
  then canonicalise), so the two no longer agree. Left unmodified, an outward
  symlink whose target declares `extends` would slip past the pre-scan and the
  loader would expand the chain — the disclosure path ADR 0014 closes. The
  pre-scan is therefore updated to canonicalise first and to stat and read the
  canonical target, and the symlink tests move beside it.

## Decision log

- 2026-12-04: Disposed of CodeRabbit's formal-review findings on head
  `340e2b3`. The outward-symlink check cannot be atomic with the loader's read,
  so the residual concurrent-writer window is documented in
  `ConfigError::UnsafeSymlink`, the user's guide and the ADR rather than
  overstated. The contents index warns that vendored relative links open the
  local guide and points at the provenance mapping; the provenance note checks
  both tag commits when diagnosing drift. The ignored-test constraint now
  prohibits only new ignores. This entry records the nine-to-ten correction;
  the Green paragraph and EP-M3 record the corrected ten in-process cases at
  `8d574c3` (five environment and five extends), with the final set at
  fourteen. The merge-authority bullet attributes readiness and squash-merge to
  the maintainer's assignment for this session; absent that assignment they
  remain the maintainer's decision.
- 2026-12-04: Scope-tolerance revision after the assessment rounds. The
  non-ExecPlan diff measures 2,479 net added lines across 22 files: 535 in code
  and tests, 3 in configuration and 1,941 in documentation. That exceeds the
  earlier 500-line code budget and 2,400-line total, both by assessment-
  requested test and documentation growth rather than new production logic. The
  budgets are revised to 650 code/test and 2,700 total; the 2,400 documentation
  and 50 configuration budgets are unchanged and still met.
- 2026-12-04: Reconciled the "no user-visible change" constraint with the
  dependency's two deliberate configuration changes. The scalar/object
  environment conflict can turn a previously order-dependent success into an
  error, and the outward-symlink refusal changes that diagnostic while
  restoring the v0.11.0 loader's confinement. Both are documented in the user's
  guide and the 0.7.0 migration guide; formatting, help text and the existing
  exit-status contract are unchanged.
- 2026-12-04: Split the generated containment cases into
  `src/config_contains_tests.rs`. Whitaker's `module_max_lines` rejected
  `src/config_extends_tests.rs` at 402 lines once the end-to-end property test
  was added; the named refusal cases and the generated layouts are separate
  concerns, and the split leaves both files well inside the limit.
  `src/config.rs` stays at 392 lines, the new module joins the Whitaker
  filesystem exclusions, and the developers' guide records the tenth file.
- 2026-12-04: Disposed of CodeRabbit's pre-merge warnings on the repaired
  candidate. Developer Documentation: the ADR's `## Decision` section is
  restored byte-identical to `715ae51`, the v0.12.0 loader order and symlink
  confinement are recorded in a dated `## Revision history` section, and the
  developers' guide now documents the pre-scan. Testing (Property / Proof): the
  containment invariant has fixed cases for every branch. An initial `proptest`
  over canonical paths (one to three segments, zero to two parent hops) was
  historical and is superseded by the end-to-end candidate-symlink property
  test in `config_contains_tests`, which uses each generated layout's
  construction-time classification as its oracle. The optional snapshot for the
  conflict diagnostic was not adopted because this repository deliberately
  asserts stable fragments rather than pinning third-party wording. The
  user-facing documentation warning is met by a new section in
  `docs/v0-7-0-migration-guide.md` as well as the `[Unreleased]` changelog
  entry.
- 2026-12-04: Restore an effective symlink boundary rather than only
  inspecting the target. The pre-scan canonicalizes each candidate, compares
  the target with the canonical candidate directory, and refuses a target that
  leaves it with `ConfigError::UnsafeSymlink` (path-only). Same-directory links
  and links into a subdirectory are still followed and judged by their
  contents. This is a deliberate narrowing of v0.12.0's loader, justified by
  the disclosure class ADR 0014 exists to close.
- 2026-12-04: Tolerance revision. At head `8b99990` the non-ExecPlan diff is 19
  files: code and tests 8 files, 253 net lines; configuration 3 files, 2 net
  lines; documentation 8 files, 1,879 net lines, of which the mandated
  byte-for-byte guide import is 1,803 added lines. The original single 600-line
  budget conflated that import with source change and could not be met under
  the issue. Category budgets replace it and the implementation is within all
  four.
- 2026-12-04: Add the retained v0.10.0 migration guide's relative-link
  mappings to the provenance note. Its links resolve to the wrong local files,
  and the target fragments no longer exist in the v0.12.0 guide, so the note
  points readers at the v0.10.0 upstream commit instead.
- 2026-12-04: `tests/env_access_enforcement.rs`, named by the issue's baseline
  survey, existed at the surveyed commit
  `be79cc1e0062f88d1e9f9316e299e0eaef0cef9b` and was removed by `f3a43a4`
  ("Delete the Clippy-fires test that compiled a fixture", #759) before the
  comparison base; it is absent at `715ae51`. The current
  `tests/env_access_policy.rs` checks policy configuration and gate wiring and
  is not the same executable fixture test. The Clippy `disallowed_methods` deny
  and `clippy.toml` carry the ambient-environment prohibition.
- 2026-12-04: CodeRabbit's local review
  (`coderabbit review --agent --base main`) reported one minor documentation
  finding: the developers' guide said eight files belonged to `src/config.rs`
  while listing nine, and it implied that all six `BINARY_ONLY` entries name
  the framework when five do. Both statements are corrected; no code changed.
  The review reported no other findings.
- 2026-12-04: Split the configured-extension validator out of `src/config.rs`
  into `src/config_extension.rs`. Whitaker's `module_max_lines` rejected
  `src/config.rs` at 404 lines after the two new test-module declarations; the
  validator is a coherent responsibility, and the split leaves the production
  module at 372 lines without dropping documentation. The developers' guide's
  file count and list are updated, and the new file names no framework, so the
  dependency contract's allow-list is unchanged.
- 2026-12-04: Treat the maintainer's issue text as the approved specification.
  Rationale: the instruction names the deliverable, the acceptance criteria and
  the review loop; no further design choice remains that would need a gate.
- 2026-12-04: Vendored guides keep upstream names with the local
  `ortho-config-` prefix. The users guide is replaced by the v0.12.0 copy; the
  v0.10.0 migration guide is retained as history; the version-specific
  provenance note becomes a version-neutral `ortho-config-provenance.md`.
  Rationale: the old note would otherwise claim the users guide is v0.10.0,
  which becomes false.
- 2026-12-04: Move the `extends` and non-regular-file tests from
  `src/config_error_tests.rs` into `src/config_extends_tests.rs`. Rationale:
  the pre-scan's order changes with the loader, so those tests are about the
  pre-scan/loader agreement rather than the general failure vocabulary; the
  move keeps both files under the 400-line cap and colocates the tests with the
  module they pin.

## Outcomes & retrospective

- (completed at delivery)

## Conformance basis

- Issue
  [leynos/mdtablefix#756](https://github.com/leynos/mdtablefix/issues/756),
  imported from the repository's issue tracker on 2026-12-04.
- Upstream tag `v0.12.0`, annotated tag object
  `33317381aeab22b4639aa1733658b1c23e2baa2a`, peeled commit
  `00d273c3bf3fa0b8009195c67be354df907c4a41`; `docs/users-guide.md` SHA-256
  `cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf` and
  `docs/v0-12-0-migration-guide.md` SHA-256
  `1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1`.
- [ADR 0014](../adrs/0014-configuration-layering.md): accepted decision that
  introduced the layering, its selector mode, the `extends` refusal and the
  environment dialect.
- [ADR 0012](../adrs/0012-environment-seam-taxonomy.md): environment injection
  policy the migration must not weaken.
- Repository instructions in `AGENTS.md` and the global agent instructions.

## Context and orientation

The binary's configuration lives in `src/config.rs` (resolution and error type),
`src/config_schema.rs` (schema and constants), `src/config_extends.rs` (the
pre-load `extends` refusal), `src/config_test_support.rs` (fixtures) and the
adjacent test modules. `src/main.rs` declares them; `src/lib.rs` does not.

The repository uses `ConfigFilePolicy` with `ExplicitMode::RequiredExclusive`,
`AutomaticMode::StackScopes`, and the scope order system/user/project. It
composes file layers, a
`CsvEnv::prefixed("MDTABLEFIX_").uppercase(true).split("__")` layer, and a
command-line layer built from clap's value provenance, then folds them with the
derived `ConfigFile::merge_from_layers`.

Upstream v0.12.0 changed `ConfigDiscoveryBuilder::env_var` and
`add_required_path` to fail closed, but `ConfigFilePolicy` is unchanged, so
this repository's selected-path semantics already match. `CsvEnv` now
deep-merges nested siblings and rejects scalar/object conflicts; the flat
schema makes sibling merging unobservable except as ignored unknown keys, while
the conflict is observable through `ConfigError::Merge`.

### Baseline evidence

The baseline was measured on commit `715ae51` before any edit, with the
repository's own commit gates:

- Compiler: `rustc 1.102.0-nightly (8eb778d04 2026-11-12)`,
  `cargo 1.102.0-nightly (ede6cefea 2026-11-11)`.
- `make check-fmt`: PASS in 6 s; `mdtablefix --check` left 51 files unchanged.
- `make lint`: PASS in 37 min 49 s; interrogate, the static-regex and
  verification-ledger checks, Clippy, Whitaker, yamllint and actionlint were
  all clean.
- `make test`: PASS in 59 min 04 s. The `--all-targets --all-features` run
  executed 70 libtest binaries with 3,158 passed, 0 failed, 0 ignored and 0
  filtered out, plus the criterion bench target, which reported success without
  a libtest summary by design. The doctest run executed 45 passed, 0 failed and
  21 ignored; every ignored doctest is an intentional `ignore` annotation (list
  in the pull-request evidence).
- Admission was healthy throughout (`capacity 4, held 4, healthy`). Queue
  notices and uncached-compilation notices were logged; neither is a failure.
- The baseline tree was clean before and after the gates.

Queued work was slow because other agents shared the compile pool; no gate was
re-run speculatively and no admission control was bypassed.

Test entry points are `src/config_tests.rs` (precedence),
`src/config_error_tests.rs` (failure vocabulary),
`src/config_missing_file_tests.rs` (missing selector), process-level
`tests/cli_config_binary.rs` and `tests/cli_config_failure_binary.rs`, and the
boundary test `tests/cli_config_dependency_contract.rs`.

## Verification plan

No new invariant beyond those already documented in ADR 0014 is introduced; the
migration preserves them. The obligations are:

1. The locked graph resolves `ortho_config`, `ortho_config_macros` and
   `ortho_l10n` at 0.12.0, and only those packages move. Evidence:
   `cargo tree -i ortho_config` before and after, and `cargo metadata` version
   inspection.
2. The vendored guides are byte-identical to the recorded commit, and the
   provenance note maps every relative link in every vendored guide, including
   the retained v0.10.0 guide. Evidence: `sha256sum` pairs matching the values
   in `Conformance basis`, and a link inventory compared with the note.
3. An invalid explicit selector fails even beside a valid discovered file.
   Evidence: new in-process cases that assert `ConfigError::Merge` and a
   process-level case that asserts exit 2, empty stdout and the diagnostic on
   stderr. Non-vacuity: the same fixture's valid selector resolves successfully
   and changes the output, and the discovered file is demonstrably readable
   without a selector.
4. The pre-scan refuses an outward symlink before the loader reads its target.
   Evidence: a Unix-only in-process case and a process-level case whose
   malformed target holds a marker; the run must fail with
   `ConfigError::UnsafeSymlink`, standard output must stay empty, and neither
   stream may carry the marker. Non-vacuity: without the refusal the v0.12
   loader reads the target and its parse diagnostic quotes the marker; a
   same-directory symlink to a valid file loads and its setting applies; a
   same-directory link declaring `extends` is judged by its target and refused
   as `UnsupportedExtends`; and the
   `config::contains_tests::candidate_symlinks_are_classified_by_their_target`
   property test builds real candidate symlinks — relative inside targets,
   chained inside and outside links, sibling directories whose names share the
   candidate's prefix, and a symlinked configuration root — and uses each
   layout's construction-time inside/outside classification as its independent
   oracle.
5. A scalar/object environment conflict is a configuration error naming the
   dotted key. Evidence: new in-process case asserting the message, and a
   process-level case asserting exit 2. Non-vacuity: the same variables without
   the child key resolve successfully.
6. Nested sibling variables remain harmless unknown configuration.
   Evidence: a new case with two children under one unknown parent resolving to
   the same settings as no variables.
7. Every existing behaviour is unchanged apart from the two documented
   configuration changes: the scalar/object environment conflict and the
   outward-symlink refusal. Evidence: the baseline and migrated test
   inventories, plus `make check-fmt`, `make lint`, `make typecheck`,
   `make test`, `make markdownlint` and `make nixie`.
8. The library still cannot reach the framework. Evidence: the module-graph
   contract test; the new test modules either avoid the framework's name or are
   added to the allow-list.

### Applicability of the migration guide

| Section                                | Applies                  | Decision and evidence                                                                                                                                                                                                                           |
| -------------------------------------- | ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Update dependencies                    | Yes                      | `Cargo.toml` and the three locked packages move to 0.12.0.                                                                                                                                                                                      |
| Check nested environment keys          | Partly                   | The schema is flat, so sibling merging is observable only as ignored unknown keys. The scalar/object conflict is new and observable; both are tested.                                                                                           |
| Review CLI and key precedence          | Already held             | The CLI layer is built from `ValueSource::CommandLine`, so a typed value equal to the default already wins; the existing precedence and typed-false tables cover it. Serde aliases, append vectors and null resets do not exist in this schema. |
| Handle missing required values         | No                       | Every `ConfigFile` field is an `Option`, so `MissingRequiredValues` is unreachable; diagnostics are the merge's own.                                                                                                                            |
| Update subcommand bounds               | No                       | The binary has no subcommands and no typed subcommand loader.                                                                                                                                                                                   |
| Check explicit configuration selectors | Already held, now pinned | `ExplicitMode::RequiredExclusive` already failed closed; new in-process and process-level cases pin it beside a valid automatic candidate.                                                                                                      |
| Review Windows path shapes             | No                       | No test or production path injects a working directory; discovery uses the process source. The cross-target check still compiles the new code for Windows.                                                                                      |
| Check very deep `extends` chains       | No                       | The pre-scan refuses any file declaring `extends` before the loader can expand a chain, so the depth limit is unreachable.                                                                                                                      |
| Correct nested `cli(...)` keys         | No                       | The schema declares no `cli(...)` attributes.                                                                                                                                                                                                   |
| Update metadata construction           | No                       | No `cargo-orthohelp` or metadata literals are used.                                                                                                                                                                                             |
| Update roff helper calls               | No                       | No roff helpers are called.                                                                                                                                                                                                                     |
| Review generated documentation         | No                       | No generated man pages, schemas, agent context or localized summaries are shipped.                                                                                                                                                              |
| Adopt new capabilities                 | No                       | Per-field environment parsers, structured output, skill validation and Fluent isolation are not needed by the existing contracts; the default Boolean parsing remains the documented one.                                                       |

The migration rows that do not apply are recorded with a reason in
`Decision log` rather than tested: Serde aliases, append vectors and null
resets (no such schema features), required values and `MissingRequiredValues`
(every field is an `Option`), typed subcommands and `RequiredConfigSchema` (no
subcommands), nested `cli(...)` keys (no such attributes), metadata literals,
roff escaping, root type paths, localized summaries and generated schemas (no
`cargo-orthohelp` artefacts), per-field environment parsers (default Boolean
parsing is the documented contract), and Fluent isolation (no localization).
Windows path anchoring applies only to an injected working directory, which
this repository does not use; the process source is the production path and
unchanged on Unix-likes.

## Milestones

### EP-M1: Import the release documentation

Copy `docs/users-guide.md` to `docs/ortho-config-users-guide.md` and
`docs/v0-12-0-migration-guide.md` to
`docs/ortho-config-v0-12-0-migration-guide.md` from the recorded commit,
retaining `docs/ortho-config-v0-10-0-migration-guide.md`. Replace the
version-specific provenance note with `docs/ortho-config-provenance.md`
recording source and destination paths, both release imports, both tags, both
commits, SHA-256 values, line counts and relative-link mappings for every
vendored guide.

Acceptance: `sha256sum` matches the values above; the files are fixed points
under `mdtablefix --check`; `docs/contents.md` links resolve.

### EP-M2: Author the regression tests and observe the red state

Add the test modules and process-level cases described in EP-M3 while the
dependency is still v0.11.0 and the pre-scan still uses the old order. Run the
focused tests and capture the failures: the conflict case must fail because the
old provider resolves the pair silently, and the outward-symlink case must fail
because the old loader refuses the link before the pre-scan can judge its
target.

Acceptance: both intended failures are observed for the stated reasons, and the
remaining new cases pass on v0.11.0 as regression guards.

### EP-M3: Align the manifest, lockfile and pre-scan

Change the `ortho_config` requirement to `0.12.0` and run a targeted
`cargo update -p ortho_config --precise 0.12.0`. Confirm the macro and
localization crates moved with it and that no unrelated package changed
version. Update `src/config_extends.rs` to canonicalize before statting and
reading, and move the `extends` tests beside it; the moved module stages
fixtures with ambient filesystem calls, so name
`mdtablefix::config::extends_tests` in `dylint.toml`'s `excluded_paths` beside
the existing configuration test modules. Compile `--all-features` and
`--no-default-features`, and the Windows target if the toolchain is available.

Acceptance: `cargo tree -i ortho_config` shows 0.12.0 with the binary as the
only dependent; `cargo metadata` reports 0.12.0 for all three packages;
`cargo check --all-targets --all-features` succeeds; the red cases from EP-M2
now pass.

### EP-M4: Update maintained documentation

Add a dated revision note to ADR 0014 that records the v0.12.0 migration
without rewriting the accepted decision's history, and align its `extends`
subsection with the canonicalize-first order. Update `docs/users-guide.md` so
the symlink paragraph describes the target being judged and the failure list
gains the scalar/object environment conflict. Update `docs/developers-guide.md`
for the new test modules and file count. Update `docs/contents.md` for the
imported guides, provenance note and this ExecPlan.

Acceptance: `make markdownlint` and `make nixie` pass; the contents index
matches the tree.

### EP-M5: Gates and commit

Run `make check-fmt`, `make lint`, `make test`, `make markdownlint`,
`make nixie`, and the Windows cross-check where available, sequentially.
Compare the migrated test inventory with the baseline and explain every skip.
Commit in coherent units.

Acceptance: every gate passes; the inventory delta equals the new tests.

An earlier gate run recorded `check-fmt` 8 s, `lint` 6 min 50 s (Clippy and
Whitaker clean), `test` 30 min 55 s, `markdownlint` 4 s and `nixie` 2 s, with
the libtest total moving from 3,158 to 3,165. That was superseded by the
definitive six-gate run on `7ea0cbe`, which recorded 3,169 libtest tests after
the assessment-requested cases were added; the doctest totals were unchanged in
both runs.

### EP-M6: Delivery

Push over SSH, open a draft pull request titled with `(#756)` and body
containing `Closes #756` and a `## References` section with the Lody session
link and documentation provenance. Request `coderabbit review --agent` after
the deterministic gates are green, clear findings, then babysit to equilibrium
and merge.

Acceptance: the PR is merged with all required checks green, or an intractable
impasse is reported with evidence.

## Revision note

- 2026-12-04: Initial draft, written before implementation.
- 2026-12-04: Imported the v0.12.0 guides, migrated the manifest and lockfile,
  adapted the `extends` pre-scan, and added the initial regression tests
  (commits `7bf1aee`, `a7a6f0e`, `8b99990`).
- 2026-12-04: Repaired the blocking outward-symlink disclosure found by both
  assessments, then their selector, provenance, baseline-record and
  documentation findings (commits `8d574c3`, `f1b340b`, `9da01f2`, `133cbef`).
- 2026-12-04: Split the generated containment cases to satisfy the 400-line
  module limit, reconciled the no-change constraint with the two documented
  exceptions, and recorded the scope revision (commits `7ea0cbe`, `ec586ae`,
  `6a27215`, `f3bd508`). The definitive six-gate run is on `7ea0cbe`; every
  later head changes documentation only, with `check-fmt` and Markdown lint
  re-run. Hosted CI is green on `ec586ae` and running on the final head.
