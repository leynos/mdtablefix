#!/usr/bin/env bash
# A longer closing delimiter must leave the span ineligible for trimming.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/verus-mutation-mirror.sh
. "${script_dir}/verus-mutation-mirror.sh"

repo_root="$(cd -- "${1:-.}" && pwd)"
cd "${repo_root}"
proof_dir="$(mktemp -d "${repo_root}/verus/.inline-mutation-XXXXXX")"
trap 'rm -rf -- "${proof_dir}"' EXIT
mirror_verus_proof_tree "${repo_root}" "${proof_dir}"

kernel=src/wrap/tokenize/inline_kernel.rs
sed 's/^    width == held/    width >= held/' "${kernel}" > "${proof_dir}/${kernel}"
if cmp -s "${kernel}" "${proof_dir}/${kernel}"; then
    echo "Inline closing mutation did not apply" >&2
    exit 1
fi

output_file="${proof_dir}/verus.out"
# shellcheck disable=SC2086
if ${VERUS_RUN:?VERUS_RUN must be set} --proof-file "${proof_dir}/lib.rs" > "${output_file}" 2>&1; then
    show_mutation_output "${output_file}"
    echo "Longer inline closer unexpectedly verified" >&2
    exit 1
fi
show_mutation_output "${output_file}"
assert_failures_attributed "${output_file}" inline_kernel.rs
assert_only_pin_block "${output_file}" inline_kernel.rs 'out == (width == held && !escaped)'
has_all_pins "${output_file}" 'verification results::'
echo "Inline mutation confirmed rejection of a longer closing run"
