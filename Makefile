.PHONY: help all clean test bench build release lint lint-clippy lint-rustdoc lint-whitaker typecheck fmt check-fmt check-ripgrep check-static-regexes check-verification-ledger check-prover-tools verus-install verus verus-selftest verus-mutation verus-fence-mutation verus-compression-mutation markdownlint nixie mutants test-workflow-contracts interrogate

APP ?= mdtablefix
WHITAKER ?= whitaker
CARGO ?= $(or $(shell command -v cargo 2>/dev/null),$(HOME)/.cargo/bin/cargo)
BUILD_JOBS ?=
MUTANTS_JOBS ?= 3
# Where `cargo-mutants` builds. Per worktree, so two runs cannot collide.
MUTANTS_TMPDIR ?= $(HOME)/.cache/mdtablefix/mutants/$(notdir $(CURDIR))
CLIPPY_FLAGS ?= --workspace --all-targets --all-features -- -D warnings
MDLINT ?= $(shell command -v markdownlint-cli2 2>/dev/null || printf '%s' "$$HOME/.bun/bin/markdownlint-cli2")
# `make fmt` and `make check-fmt` call mdtablefix directly. `--git` selects the
# Markdown files Git tracks and `--include-untracked` adds the untracked files
# Git does not ignore, so a new document is formatted before it is staged.
# Both modes need mdtablefix 0.6.0 or later; CI pins the version at the
# install-mdtablefix step.
MDTABLEFIX ?= mdtablefix
MDTABLEFIX_SELECT = --git --include-untracked
MDTABLEFIX_RULES = --wrap --renumber --breaks --ellipsis --fences
NIXIE ?= nixie
RG ?= rg
PROVER_TOOLS ?= uvx --from git+https://github.com/leynos/rust-prover-tools@$(shell cat tools/rust-prover-tools/REF) prover-tools
# The pinned Verus release uses the solver at `VERUS_Z3_PATH`, which is where
# `install-prover-tools` in CI and `make verus-install` locally both put it.
# The proof targets install no prover: CI installs through the shared action,
# and a developer runs `make verus-install` once. `verus run` still ensures the
# Rust toolchain Verus builds with, through `rustup`, which no installer
# provisions.
#
# The path is exported rather than written into `VERUS_RUN`: the mutation gates
# expand `VERUS_RUN` by word splitting, which would keep any quotes around it.
VERUS_Z3_PATH ?= $(CURDIR)/.verus/z3/z3
export VERUS_Z3_PATH
VERUS_RUN ?= env -u RUSTUP_TOOLCHAIN $(PROVER_TOOLS) verus run --repo-root . --no-install-missing

UV ?= uv
UV_ENV = UV_CACHE_DIR=.uv-cache UV_TOOL_DIR=.uv-tools
# The CV-005 CodeScene contracts live in shared-actions and run from a full
# commit, so a fix is a pin bump. `.github/cv005.toml` holds this repository's
# only parameters.
CV005_CONTRACTS_REF ?= 56b5ee0bdce16f04c9dab3a401be5a5fdedacd11
CV005_CONTRACTS = $(UV_ENV) $(UV) tool run --python 3.13 \
	--from 'git+https://github.com/leynos/shared-actions@$(CV005_CONTRACTS_REF)\#subdirectory=packages/cv005-contracts' \
	cv005-contracts

test-workflow-contracts: ## Check the CV-005 CodeScene workflow contracts
	$(CV005_CONTRACTS) check --repository .
# The development build standard (concordat rule `rust-build-defaults`):
# the parallel rustc frontend and, on Linux, the mold linker. An assigned
# RUSTFLAGS replaces every `rustflags` table in .cargo/config.toml, so each
# recipe that sets it composes these onto any inherited value (CI's
# setup-rust exports one), except coverage, which stays on LLVM and the
# platform linker, and lint-whitaker, which assigns only `-D warnings`.
BUILD_HOST_OS := $(shell uname -s)
STANDARD_RUSTFLAGS := -Zthreads=8$(if $(filter Linux,$(BUILD_HOST_OS)), -Clink-arg=-fuse-ld=mold)

build: target/debug/$(APP) ## Build debug binary
release: target/release/$(APP) ## Build release binary

all: release test-workflow-contracts ## Default target builds release binary

clean: ## Remove build artifacts
	$(CARGO) clean

test: ## Run tests with warnings treated as errors
	$(CARGO) fetch --locked
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }-D warnings $(STANDARD_RUSTFLAGS)" $(CARGO) test --workspace --all-targets --all-features $(BUILD_JOBS)
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }-D warnings $(STANDARD_RUSTFLAGS)" $(CARGO) test --workspace --doc --all-features $(BUILD_JOBS)

bench: ## Run the observer-boundary wrapping benchmarks with warnings denied
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }-D warnings $(STANDARD_RUSTFLAGS)" $(CARGO) bench --features bench-internals --bench wrap_observer

target/%/$(APP): ## Build binary in debug or release mode
	$(if $(findstring release,$(@)),RUSTFLAGS="$${RUSTFLAGS-}",RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(STANDARD_RUSTFLAGS)") $(CARGO) build $(BUILD_JOBS) $(if $(findstring release,$(@)),--release) --bin $(APP)

# `CLIPPY_FLAGS` carries `--workspace`, so this one invocation lints every
# member, `test-macros` included, in its own right rather than as a capped
# dependency. Issue #439 made the two packages one workspace and retired the
# second, `--manifest-path` invocation this recipe used to carry.
# Interrogate measures docstring presence in the Python files under
# INTERROGATE_TARGETS; add a new Python directory there. No `--python` pin: a
# managed interpreter would be downloaded.
INTERROGATE_VERSION ?= 1.7.0
INTERROGATE_TARGETS ?= scripts
INTERROGATE = $(UV) tool run --from 'interrogate==$(INTERROGATE_VERSION)' interrogate --fail-under 100

# To list each undocumented definition, run
# `make interrogate INTERROGATE_TARGETS="-vv scripts"`.
interrogate: ## Enforce complete Python docstring coverage
	$(INTERROGATE) $(INTERROGATE_TARGETS)

lint: interrogate lint-clippy lint-rustdoc lint-whitaker yamllint actionlint ## Run workspace lints, Python docstring checks and YAML checks

lint-clippy: check-static-regexes check-verification-ledger ## Run Clippy with warnings denied
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(STANDARD_RUSTFLAGS)" $(CARGO) clippy $(CLIPPY_FLAGS)

lint-rustdoc: ## Check workspace documentation with warnings denied
	env -u CARGO_ENCODED_RUSTDOCFLAGS RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(STANDARD_RUSTFLAGS)" RUSTDOCFLAGS="$${RUSTDOCFLAGS:+$$RUSTDOCFLAGS }-D warnings" $(CARGO) doc --workspace --all-features --no-deps $(BUILD_JOBS)

# The Dylint driver compiles the lint libraries with its own cargo, so it must
# not inherit the cargo-level overrides that name a codegen backend or a target
# for *this* build: those break the driver's compile. `RUSTFLAGS` is the
# exception. Whitaker runs under the toolchain its installer manages, so it
# takes none of the development standard: the literal `RUSTFLAGS` below
# displaces the `rustflags` tables and inherits nothing from the caller.
WHITAKER_CLEAN_ENV = env -u CARGO_ENCODED_RUSTFLAGS \
	-u CARGO_PROFILE_DEV_CODEGEN_BACKEND -u CARGO_BUILD_TARGET \
	-u CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER \
	-u CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS -u CFLAGS -u LDFLAGS

lint-whitaker: ## Run the Whitaker Dylint suite with clean driver inputs and warnings denied
	$(WHITAKER_CLEAN_ENV) RUSTFLAGS="-D warnings" DYLINT_RUSTFLAGS="-D warnings" $(WHITAKER) --all -- --workspace --all-targets --all-features


typecheck: ## Type-check all targets and features
	RUSTFLAGS="$${RUSTFLAGS:+$$RUSTFLAGS }$(STANDARD_RUSTFLAGS)" $(CARGO) check --workspace --all-targets --all-features $(BUILD_JOBS)

fmt: ## Format Rust and Markdown sources
	$(CARGO) fmt --all
	$(MDTABLEFIX) --in-place $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)
	$(MDLINT) --fix "**/*.md"

check-fmt: ## Verify formatting
	$(CARGO) fmt --all -- --check
	$(MDTABLEFIX) --check $(MDTABLEFIX_SELECT) $(MDTABLEFIX_RULES)

check-ripgrep: ## Verify ripgrep is available
	@command -v "$(firstword $(RG))" >/dev/null 2>&1 || { \
		echo "ripgrep (rg) is required for static-regex linting" >&2; \
		exit 1; \
	}

check-static-regexes: check-ripgrep ## Reject hand-rolled static regular expressions
	@RG='$(RG)' scripts/check-static-regexes.sh .

check-verification-ledger: check-ripgrep ## Verify verification-ledger symbols exist
	@RG='$(RG)' scripts/check-verification-ledger.sh .

check-prover-tools: ## Verify the configured prover-tools runner is available
	@command -v "$(firstword $(PROVER_TOOLS))" >/dev/null 2>&1 || { \
		echo "prover-tools runner ($(firstword $(PROVER_TOOLS))) is required for Verus verification" >&2; \
		exit 1; \
	}

verus-install: check-prover-tools ## Install the pinned Verus release and Z3 solver for local runs
	$(PROVER_TOOLS) verus install --repo-root .
	$(PROVER_TOOLS) z3 install --repo-root . --install-dir .verus/z3 --cache-dir .verus/z3-archive

verus: check-prover-tools ## Verify the production-used Verus proof entry point
	$(VERUS_RUN) --proof-file verus/lib.rs

verus-selftest: check-prover-tools ## Confirm Verus rejects the deliberately false smoke proof
	@output="$$(mktemp)"; \
	if $(VERUS_RUN) --proof-file verus/smoke.rs >"$$output" 2>&1; then \
		cat "$$output"; \
		rm -f "$$output"; \
		echo "Verus smoke proof unexpectedly succeeded" >&2; \
		exit 1; \
	fi; \
	if ! grep -Fq "Verus proofs failed" "$$output"; then \
		cat "$$output"; \
		rm -f "$$output"; \
		echo "Verus smoke proof did not reach the verifier" >&2; \
		exit 1; \
	fi; \
	cat "$$output"; \
	rm -f "$$output"

verus-mutation: check-prover-tools ## Confirm a wrong production classifier decision is rejected
	VERUS_RUN='$(VERUS_RUN)' scripts/check-classifier-mutation.sh .

verus-fence-mutation: check-prover-tools ## Confirm a wrong production fence closing rule is rejected
	VERUS_RUN='$(VERUS_RUN)' scripts/check-fence-mutation.sh .

verus-compression-mutation: check-prover-tools ## Confirm a wrong fence-compression emission decision is rejected
	VERUS_RUN='$(VERUS_RUN)' scripts/check-compression-mutation.sh .

verus-emission-mutation: check-prover-tools ## Confirm a weakened normalized-emission clause is rejected
	VERUS_RUN='$(VERUS_RUN)' scripts/check-emission-mutation.sh .

verus-blank-tag-mutation: check-prover-tools ## Confirm dropping the blank-tag read-back is rejected
	VERUS_RUN='$(VERUS_RUN)' scripts/check-blank-tag-mutation.sh .

verus-marker-mutation: check-prover-tools ## Confirm a specification that forgets the marker family is rejected
	VERUS_RUN='$(VERUS_RUN)' scripts/check-marker-mutation.sh .

markdownlint: ## Lint Markdown files
	$(MDLINT) "**/*.md"

nixie: ## Validate Mermaid diagrams
	nixie --no-sandbox

mutants: ## Run mutation testing over the selection module
	@# Absolute, and outside the tree under test. Absolute because the tool's
	@# own child processes run inside the scratch copy of the tree, where a
	@# relative path does not exist. Outside because those children inherit
	@# TMPDIR, and a test suite whose temporary directories land inside this
	@# repository would fail the `--git` scenarios that assert on being outside
	@# one. `$HOME/.cache` is neither `/tmp`, which is not a build target here,
	@# nor inside the worktree.
	@mkdir -p $(MUTANTS_TMPDIR)
	TMPDIR=$(MUTANTS_TMPDIR) $(CARGO) mutants -j $(MUTANTS_JOBS)

help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?##' $(MAKEFILE_LIST) | \
	awk 'BEGIN {FS=":"; printf "Available targets:\n"} {printf "  %-20s %s\n", $$1, $$2}'

YAMLLINT ?= yamllint
ACTIONLINT ?= actionlint

.PHONY: yamllint actionlint

# yamllint reads `.yamllint.yml`, which extends `.yamllint-estate.yml`, and
# resolves that path against the current directory, so run it from the root.
yamllint: SHELL := bash
yamllint: .SHELLFLAGS := -eo pipefail -c
yamllint: ## Lint every tracked YAML file strictly
	git ls-files -z '*.yml' '*.yaml' | xargs -0 -r $(YAMLLINT) --strict --

actionlint: ## Lint the GitHub Actions workflows (and their shell scripts when ShellCheck is on PATH)
	$(ACTIONLINT)
