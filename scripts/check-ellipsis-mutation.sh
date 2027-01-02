#!/usr/bin/env bash
# Reject an extra residual dot without editing the production worktree.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/verus-mutation-mirror.sh
. "${script_dir}/verus-mutation-mirror.sh"
repo_root="$(cd -- "${1:-.}" && pwd)"
cd "${repo_root}"
proof_dir="$(mktemp -d "${repo_root}/verus/.ellipsis-mutation-XXXXXX")"
trap 'rm -rf -- "${proof_dir}"' EXIT
mirror_verus_proof_tree "${repo_root}" "${proof_dir}"
kernel=src/ellipsis/kernel.rs
output_file="${proof_dir}/verus.out"

sed 's@(len / 3, len % 3)@(len / 3, len % 3 + 1)@' "${kernel}" >"${proof_dir}/${kernel}"
if cmp -s "${kernel}" "${proof_dir}/${kernel}"; then
    echo 'Extra-dot mutation did not apply' >&2
    exit 1
fi

# The Makefile supplies the runner with its toolchain and repository arguments.
# shellcheck disable=SC2086
if ${VERUS_RUN:?VERUS_RUN must be set} --proof-file "${proof_dir}/lib.rs" >"${output_file}" 2>&1; then
    echo 'Extra-dot mutation unexpectedly verified' >&2
    exit 1
fi
show_mutation_output "${output_file}"
assert_failures_attributed "${output_file}" kernel.rs
assert_only_pin_block "${output_file}" kernel.rs 'result.1 == len % 3'
has_all_pins "${output_file}" 'verification results::'
echo 'Extra-dot mutation violated the remainder contract'
