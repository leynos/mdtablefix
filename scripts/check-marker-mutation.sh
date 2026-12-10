#!/usr/bin/env bash
# Confirm that the specification's own marker comparison is load-bearing.
#
# `make verus-fence-mutation` mutates the production closing body, which shows
# the proof reads production code. It does not show that the *specification*
# distinguishes marker families: a mutated production body fails against an
# unchanged `spec_closes` either way. This gate supplies the complementary
# control the issue's non-vacuity section asks for -- drop the marker-character
# check from the specification and require the tilde/backtick witness to fail.
#
# `lemma_witness_marker_family_holds_the_region` states that a four-tilde line
# does not close a backtick opener, that the line therefore stays literal, and
# that the opener is still open afterwards. With the comparison gone the line
# closes the block, so the witness's conclusion is false. A gate that still
# verified would mean the witness was decoration and the marker family was not
# actually pinning anything.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/verus-mutation-mirror.sh
. "${script_dir}/verus-mutation-mirror.sh"

repo_root="$(cd -- "${1:-.}" && pwd)"
cd "${repo_root}"

proof_dir="$(mktemp -d "${repo_root}/verus/.marker-mutation-XXXXXX")"
proof_file="${proof_dir}/lib.rs"
output_file="${proof_dir}/verus.out"

cleanup() {
    rm -rf -- "${proof_dir}"
}
trap cleanup EXIT

mirror_verus_proof_tree "${repo_root}" "${proof_dir}"

# The mutation: `marker == state.marker` becomes `marker == marker`. The
# comparison stays syntactically present and the binding stays used, so the
# mutated specification compiles cleanly and the only change is that the marker
# character no longer constrains the closing answer.
sed 's@&& marker == state.marker@\&\& marker == marker@' \
    "${repo_root}/verus/fence_spec.rs" \
    > "${proof_dir}/fence_spec.rs"
if cmp -s "${repo_root}/verus/fence_spec.rs" \
    "${proof_dir}/fence_spec.rs"; then
    echo "Marker-family mutation did not apply" >&2
    exit 1
fi

# shellcheck disable=SC2086
if ${VERUS_RUN:?VERUS_RUN must be set} \
    --proof-file "${proof_file}" > "${output_file}" 2>&1; then
    show_mutation_output "${output_file}"
    echo "Marker-family mutation unexpectedly verified" >&2
    exit 1
fi

# The failure has to be the witness's own conclusion, not a parse error or an
# unrelated obligation. Three modules are expected to fail beside it: the
# specification's own compressed-closing lemma, whose conclusion names the
# mutated comparison, and the production closing body, whose postcondition
# compares against it. The witness name must still be read from the witness's
# own error block, which is what distinguishes this detection from a run that
# merely failed somewhere.
if ! assert_failures_attributed "${output_file}" \
        fence_spec.rs plan_spec_witnesses.rs kernel.rs || \
    ! assert_pins_in_block "${output_file}" plan_spec_witnesses.rs \
        "lemma_witness_marker_family_holds_the_region" || \
    ! has_all_pins "${output_file}" "verification results::"; then
    show_mutation_output "${output_file}"
    echo "Marker-family mutation did not falsify the marker witness" >&2
    exit 1
fi

show_mutation_output "${output_file}"
echo "Marker-family mutation confirmed the expected witness rejection"