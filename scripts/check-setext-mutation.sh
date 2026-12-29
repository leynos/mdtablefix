#!/usr/bin/env bash
# Mark only heading text and require the production coverage proof to reject it.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/verus-mutation-mirror.sh
. "${script_dir}/verus-mutation-mirror.sh"
root="$(cd -- "${1:-.}" && pwd)"
cd "${root}"
mirror="$(mktemp -d "${root}/verus/.setext-mutation-XXXXXX")"
trap 'rm -rf -- "${mirror}"' EXIT
mirror_verus_proof_tree "${root}" "${mirror}"
source_path=src/classify_kernel_consumers.rs
sed 's/let protect = starts\[index\] || .*/let protect = starts[index];/' \
    "${root}/${source_path}" > "${mirror}/${source_path}"
if cmp -s "${root}/${source_path}" "${mirror}/${source_path}"; then
    echo "Setext coverage mutation did not apply" >&2
    exit 1
fi
output="${mirror}/verus.out"
# shellcheck disable=SC2086
if ${VERUS_RUN:?VERUS_RUN must be set} --proof-file "${mirror}/lib.rs" >"${output}" 2>&1; then
    echo "Marking only the heading text unexpectedly verified" >&2
    exit 1
fi
show_mutation_output "${output}"
grep -Fq 'verification results::' "${output}"
grep -Fq 'invariant not satisfied' "${output}"
grep -Fq 'result@[i] == (starts@[i]' "${output}"
echo "Setext coverage mutation rejected"
