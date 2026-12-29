#!/usr/bin/env bash
# Reject a missed solid seam and the old multi-space hard-break rule.
set -euo pipefail

# shellcheck source=scripts/verus-mutation-mirror.sh
. "$(dirname "${BASH_SOURCE[0]}")/verus-mutation-mirror.sh"
root="$(pwd)"
mirror="$(mktemp -d "${root}/verus/.seam-mutation-XXXXXX")"
trap 'rm -rf -- "${mirror}"' EXIT
mirror_verus_proof_tree "${root}" "${mirror}"
source_path=src/wrap/inline/seams.rs

check_rejection() {
    local edit="$1" clause="$2" log="${mirror}/verus.out"
    sed "${edit}" "${source_path}" > "${mirror}/${source_path}"
    if cmp -s "${source_path}" "${mirror}/${source_path}"; then
        echo "Mutation did not apply" >&2
        exit 1
    fi
    # shellcheck disable=SC2086
    if ${VERUS_RUN:?} --proof-file "${mirror}/lib.rs" >"${log}" 2>&1 ||
        ! assert_failures_attributed "${log}" seams.rs ||
        ! assert_only_pin_block "${log}" seams.rs "${clause}"; then
        show_mutation_output "${log}"
        echo "Expected rejection of ${clause}" >&2
        exit 1
    fi
    echo "Verified rejection of ${clause}"
}

check_rejection 's/^{ left && right }$/{ left || right }/' 'result == (left && right)'
check_rejection '/^while (!final_line/,$ { /after { end }/s/end/if bytes.len() - end > 1 { bytes.len() } else { end }/; }' 'bytes@[result - 1] != 32'
