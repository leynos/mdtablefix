#!/usr/bin/env bash
# Reject both loss of structural indentation and retention of root indentation.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/verus-mutation-mirror.sh
. "${script_dir}/verus-mutation-mirror.sh"
cd "${1:-.}"
proof_dir="$(mktemp -d "$PWD/verus/.break-mutation-XXXXXX")"
trap 'rm -rf -- "$proof_dir"' EXIT
mirror_verus_proof_tree "$PWD" "$proof_dir"
kernel=src/breaks/containment.rs
output="$proof_dir/verus.out"

for policy in false true; do
    sed "s/if depth > 0 || content > 0 {/if $policy {/" "$kernel" > "$proof_dir/$kernel"
    if cmp -s "$kernel" "$proof_dir/$kernel"; then
        echo "Break prefix mutation did not apply" >&2
        exit 1
    fi
    # The Makefile supplies a runner with fixed arguments.
    # shellcheck disable=SC2086
    if ${VERUS_RUN:?VERUS_RUN must be set} --proof-file "$proof_dir/lib.rs" > "$output" 2>&1; then
        echo "Constant prefix policy ($policy) unexpectedly verified" >&2
        exit 1
    fi
    if ! assert_failures_attributed "$output" containment.rs ||
        ! assert_only_pin_block "$output" containment.rs 'result@ == crate::break_spec::prefix_after' ||
        ! has_all_pins "$output" 'verification results::'; then
        show_mutation_output "$output"
        echo "Unexpected verifier failure for prefix policy $policy" >&2
        exit 1
    fi
    echo "Verified rejection of constant prefix policy $policy"
done
