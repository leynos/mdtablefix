#!/usr/bin/env bash
# Reject a final release that silently leaves the pending run behind.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/verus-mutation-mirror.sh
. "${script_dir}/verus-mutation-mirror.sh"

repo_root="$(cd -- "${1:-.}" && pwd)"
cd "${repo_root}"
proof_dir="$(mktemp -d "${repo_root}/verus/.buffer-mutation-XXXXXX")"
trap 'rm -rf -- "${proof_dir}"' EXIT
mirror_verus_proof_tree "${repo_root}" "${proof_dir}"

kernel=src/process/buffer/chunks.rs
sed 's/^{ flush(state) }$/{ None }/' "${kernel}" >"${proof_dir}/${kernel}"
if cmp -s "${kernel}" "${proof_dir}/${kernel}"; then
    echo "Missing final flush to mutate" >&2
    exit 1
fi

output_file="${proof_dir}/verus.out"
# shellcheck disable=SC2086
if ${VERUS_RUN:?VERUS_RUN must be set} \
    --proof-file "${proof_dir}/lib.rs" >"${output_file}" 2>&1; then
    show_mutation_output "${output_file}"
    echo "Missing final flush unexpectedly verified" >&2
    exit 1
fi

show_mutation_output "${output_file}"
assert_failures_attributed "${output_file}" chunks.rs
assert_pins_in_block "${output_file}" chunks.rs 'final(state).pending().len() == 0'
assert_pins_in_block "${output_file}" chunks.rs 'released(result) == old(state).pending()'
has_all_pins "${output_file}" 'verification results::'
echo "Verus rejected skipping the final flush"
