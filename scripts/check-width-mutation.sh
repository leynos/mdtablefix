#!/usr/bin/env bash
# Exact-width text must fit. Blame the production predicate, not a harness failure.
set -euo pipefail

# shellcheck source=scripts/verus-mutation-mirror.sh
. "$(dirname "${BASH_SOURCE[0]}")/verus-mutation-mirror.sh"
root="$(pwd)"
mirror="$(mktemp -d "${root}/verus/.width-mutation-XXXXXX")"
trap 'rm -rf -- "${mirror}"' EXIT
mirror_verus_proof_tree "${root}" "${mirror}"
source_path=src/wrap/width.rs
sed 's/^{ columns <= limit }$/{ columns < limit }/' "${source_path}" > "${mirror}/${source_path}"
if cmp -s "${source_path}" "${mirror}/${source_path}"; then
    echo "The width mutation did not apply" >&2
    exit 1
fi
log="${mirror}/verus.out"
# shellcheck disable=SC2086
if ${VERUS_RUN:?} --proof-file "${mirror}/lib.rs" >"${log}" 2>&1 ||
    ! assert_failures_attributed "${log}" width.rs ||
    ! assert_only_pin_block "${log}" width.rs 'result == (columns <= limit)'; then
    show_mutation_output "${log}"
    echo "Expected the exact-width postcondition to fail" >&2
    exit 1
fi
echo "Verified rejection of strict width comparison"
