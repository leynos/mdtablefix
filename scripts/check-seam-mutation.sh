#!/usr/bin/env bash
# Reject a missed solid seam and incorrect hard-break emission.
set -euo pipefail

# shellcheck source=scripts/verus-mutation-mirror.sh
. "$(dirname "${BASH_SOURCE[0]}")/verus-mutation-mirror.sh"
root="$(pwd)"
mirror="$(mktemp -d "${root}/verus/.seam-mutation-XXXXXX")"
trap 'rm -rf -- "${mirror}"' EXIT
mirror_verus_proof_tree "${root}" "${mirror}"
source_path=src/wrap/inline/seams.rs

check_contract() {
    local log="$1" module="$2" clause="$3"
    if [[ "${module}" == reparse.rs ]]; then
        assert_pins_in_block "${log}" "${module}" "${clause}" &&
            assert_pins_in_block "${log}" "${module}" 'marked(result@)'
    else
        assert_only_pin_block "${log}" "${module}" "${clause}"
    fi
}

check_rejection() {
    local edit="$1" clause="$2" log="${mirror}/verus.out"
    local module="${source_path##*/}"
    sed "${edit}" "${source_path}" > "${mirror}/${source_path}"
    if cmp -s "${source_path}" "${mirror}/${source_path}"; then
        echo "Mutation did not apply" >&2
        exit 1
    fi
    # shellcheck disable=SC2086
    if ${VERUS_RUN:?} --proof-file "${mirror}/lib.rs" >"${log}" 2>&1 ||
        ! assert_failures_attributed "${log}" "${module}" ||
        ! check_contract "${log}" "${module}" "${clause}"; then
        show_mutation_output "${log}"
        echo "Expected rejection of ${clause}" >&2
        exit 1
    fi
    echo "Verified rejection of ${clause}"
}

check_rejection 's/^{ left && right }$/{ left || right }/' 'result == (left && right)'
check_rejection '/^while (!final_line/,$ { /after { end }/s/end/if bytes.len() - end > 1 { bytes.len() } else { end }/; }' 'bytes@[result - 1] != 32'

# Restore the inline production module before mutating paragraph emission.
cp "${source_path}" "${mirror}/${source_path}"
source_path=src/wrap/paragraph/reparse.rs
check_rejection 's/line.push_str("  ");/line.push_str(" ");/' 'result@ == line@ + seq!'
