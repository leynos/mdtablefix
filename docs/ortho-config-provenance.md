# Provenance of the vendored `ortho_config` guides

This note records where the vendored `ortho_config` guides came from, so a
future reader can re-sync them and prove the copies have not drifted. The
user's guide and the migration guides are byte-for-byte copies of their
upstream originals; this note sits beside them rather than inside them,
precisely so they stay byte-identical.

## Source

| Field          | Value                                      |
| -------------- | ------------------------------------------ |
| Repository     | <https://github.com/leynos/ortho-config>   |
| Tag            | `v0.12.0`                                  |
| Tag object     | `33317381aeab22b4639aa1733658b1c23e2baa2a` |
| Commit         | `00d273c3bf3fa0b8009195c67be354df907c4a41` |
| Commit date    | 2026-12-01T19:37:57Z                       |
| Commit subject | Prepare OrthoConfig v0.12.0 (#778)         |

The tag is annotated, so `v0.12.0` names the tag object and `v0.12.0^{commit}`
peels it to the commit. The documentation was read from that commit, never from
`main`, `HEAD`, or a latest-release URL, because those move.

## Imported files

| Local path                                     | Upstream path                     | SHA-256                                                            | Lines |
| ---------------------------------------------- | --------------------------------- | ------------------------------------------------------------------ | ----- |
| `docs/ortho-config-users-guide.md`             | `docs/users-guide.md`             | `cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf` | 3402  |
| `docs/ortho-config-v0-12-0-migration-guide.md` | `docs/v0-12-0-migration-guide.md` | `1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1` | 378   |

Upstream's own name for the migration guide carries a `v0-` prefix; this
repository's copy gains an `ortho-config-` prefix in front of it, so the two
names stay recognizably related while the local name says whose guide it is.

## Retained historical guide

The v0.10.0 migration guide is retained so the adoption record stays readable
beside the current release. It remains a byte-for-byte copy of its own source,
recorded when the repository adopted v0.10.0.

| Local path                                     | Upstream path                     | SHA-256                                                            | Lines |
| ---------------------------------------------- | --------------------------------- | ------------------------------------------------------------------ | ----- |
| `docs/ortho-config-v0-10-0-migration-guide.md` | `docs/v0-10-0-migration-guide.md` | `b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf` | 498   |

That file came from tag `v0.10.0`, tag object
`996e5a1c9f22ace4f55bf5dcc196d2c0524262bf`, commit
`38812c563e3953a490e3efc202609f37e21a0517` ("Prepare the 0.10.0 release and
test every documented example (#620)"), commit date 2026-10-25T02:33:53Z. The
v0.10.0 copy of the user's guide
(`84d1c97b77024224dc9220a12d4b749205d9bb2db54849185da21c969dda5575`) is no
longer vendored: the local user's guide tracks the current release. That
historical copy is recoverable from the commit above if it is ever needed.

## Relative links inside the guides

Both guides were written to sit in upstream's `docs/` directory, so their
relative links point at upstream's tree. The links were left as written,
because editing them would break the byte-for-byte property this note exists to
prove — a re-sync would then show a diff on every line that carried one. The
consequence is that a link followed from the local copy may land on the wrong
file, or on nothing at all. These tables are the mapping to use instead.

### The v0.12.0 user's guide

| Link as written                                                                                                                                                                                                          | Appears in          | Local target                                                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `v0-12-0-migration-guide.md`                                                                                                                                                                                             | user's guide (×3)   | `ortho-config-v0-12-0-migration-guide.md`, this directory                                                                                                      |
| `v0-10-0-migration-guide.md`                                                                                                                                                                                             | user's guide (×2)   | `ortho-config-v0-10-0-migration-guide.md`, this directory                                                                                                      |
| `v0-11-0-migration-guide.md`                                                                                                                                                                                             | user's guide (×2)   | unresolved: not vendored                                                                                                                                       |
| `v0-9-0-migration-guide.md`                                                                                                                                                                                              | user's guide        | unresolved: not vendored                                                                                                                                       |
| `developers-guide.md#development-build-standard`                                                                                                                                                                         | user's guide        | **wrong file**: resolves to this repository's `docs/developers-guide.md`, a different project's guide                                                          |
| `developers-guide.md#the-manual-requirement-schema-contract`                                                                                                                                                             | user's guide        | **wrong file**: same reason                                                                                                                                    |
| `adrs/adr-0004-cargo-external-subcommand-entry-point.md`                                                                                                                                                                 | user's guide        | **wrong file**: `docs/adrs/` holds this repository's own ADRs, and its 0004 is a different subject                                                             |
| `adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md`                                                                                                                                                   | user's guide        | unresolved: this repository has no ADR 0029                                                                                                                    |
| `cargo-orthohelp-design.md`                                                                                                                                                                                              | user's guide        | unresolved: not vendored                                                                                                                                       |
| `cargo-orthohelp-api-guide.md`                                                                                                                                                                                           | user's guide (×2)   | unresolved: not vendored                                                                                                                                       |
| `../examples/hello_world/`                                                                                                                                                                                               | user's guide (×2)   | unresolved: this repository has no `examples/` directory                                                                                                       |
| Reference-style links `[users-guide-behaviour]`, `[users-guide-cargo]`, `[users-guide-discovery]`, `[users-guide-policy]`, `[users-guide-scoped-discovery]` and `[users-guide-sources]`, defined at the end of the guide | retained guide (×6) | **wrong file**: each definition resolves to `docs/users-guide.md`. Wanted: `ortho-config-users-guide.md` with the same fragment; all six headings exist there. |
| `../ortho_l10n/README.md`                                                                                                                                                                                                | user's guide        | unresolved: this repository has no `ortho_l10n/` directory                                                                                                     |
| `../README.md#install-the-documentation-generator`                                                                                                                                                                       | user's guide        | **wrong file**: resolves to this repository's `README.md`, which has no such heading                                                                           |
| `../CHANGELOG.md`                                                                                                                                                                                                        | user's guide (×2)   | **wrong file**: resolves to this repository's `CHANGELOG.md`, a different project's changelog                                                                  |

### The v0.12.0 migration guide

| Link as written                                                            | Appears in            | Local target                                                                                                                       |
| -------------------------------------------------------------------------- | --------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `users-guide.md#build-the-first-layered-cli` and sixteen sibling fragments | migration guide (×17) | **wrong file**: resolves to this repository's `docs/users-guide.md`. Wanted: `ortho-config-users-guide.md`, with the same fragment |
| `adrs/adr-0029-windows-path-shapes-in-injected-working-directories.md`     | migration guide       | unresolved: this repository has no ADR 0029                                                                                        |
| `cargo-orthohelp-api-guide.md`                                             | migration guide       | unresolved: not vendored                                                                                                           |

### The retained v0.10.0 migration guide

| Link as written                                                                                                                                                                         | Appears in          | Local target                                                                                                                                                                                                                                      |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `users-guide.md#export-identifier-artefacts-for-tooling`, `#switch-a-boolean-off-from-the-command-line`, `#switch-between-named-profiles`, and `#use-the-generated-message-identifiers` | retained guide (×4) | **wrong file**: resolves to this repository's `docs/users-guide.md`. The wanted copy is `ortho-config-users-guide.md`, but those fragments describe v0.10.0 and no longer exist there; read them from the v0.10.0 upstream commit recorded above. |
| `../ortho_l10n/README.md`                                                                                                                                                               | retained guide      | unresolved: this repository has no `ortho_l10n/` directory                                                                                                                                                                                        |

The entries marked **wrong file** are the ones worth knowing about, because
they resolve *successfully* to a plausible document about something else. The
rest fail visibly, which is merely inconvenient. An unresolved link is not a
defect to be fixed by vendoring more of upstream: neither guide is linked into
the build, and everything this project actually relies on is recorded in
[ADR 0014](adrs/0014-configuration-layering.md) rather than borrowed from
upstream's prose.

## Re-syncing

A re-sync is a plain diff, because the local copies carry no added text. To
check the copies against the recorded tag:

```console
$ git -C /path/to/ortho-config rev-parse "v0.12.0^{commit}"
00d273c3bf3fa0b8009195c67be354df907c4a41
$ git -C /path/to/ortho-config show \
    "v0.12.0^{commit}:docs/users-guide.md" | sha256sum
cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf  -
$ sha256sum docs/ortho-config-users-guide.md
cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf  \
    docs/ortho-config-users-guide.md
$ git -C /path/to/ortho-config show \
    "v0.12.0^{commit}:docs/v0-12-0-migration-guide.md" | sha256sum
1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1  -
$ sha256sum docs/ortho-config-v0-12-0-migration-guide.md
1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1  \
    docs/ortho-config-v0-12-0-migration-guide.md
$ git -C /path/to/ortho-config show \
    "v0.10.0^{commit}:docs/v0-10-0-migration-guide.md" | sha256sum
b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf  -
$ sha256sum docs/ortho-config-v0-10-0-migration-guide.md
b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf  \
    docs/ortho-config-v0-10-0-migration-guide.md
```

Each pair of hashes matching is the whole check, and every pair is needed: each
guide is a copy of a different upstream file, so re-syncing one says nothing
about the others. If a pair differs, either that local copy drifted or the tag
was moved; `git rev-parse` settles which.

## Version boundary

The vendored user's guide and v0.12.0 migration guide describe `ortho_config`
v0.12.0 and nothing later. Upstream text that says a feature is "planned" or
"not yet available" describes work that is absent from v0.12.0, and so is
absent here too. The retained v0.10.0 guide describes v0.10.0 and is history,
not current guidance.

## Where these guides are used

The design that consumes them is recorded in
[ADR 0014](adrs/0014-configuration-layering.md). The adoption plan is
[the `ortho_config` v0.10.0 adoption ExecPlan](execplans/issue-666-adopt-ortho-config-v0-10-0-for-the-mdtablefix-cli.md),
which is historical, and the current migration is
[the v0.12.0 migration ExecPlan](execplans/issue-756-migrate-from-ortho-config-v0-11-0-to-v0-12-0.md).
Neither the library nor the binary links against these documents; they are
reference material.
