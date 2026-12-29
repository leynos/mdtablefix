# Check the upper triangle of the formatter's composition ledger.
# The independent stage inventory follows process_stream_inner and process_lines.
# A missing stage in the document must not shrink the expected set of pairs.
BEGIN {
    FS = "[|]"
    order = "normalize_fences convert_html_tables convert_footnote_references"
    order = order " walk_fences_and_tables convert_setext_headings fix_code_emphasis"
    order = order " renumber_lists replace_ellipsis wrap_text finish_definitions format_breaks"
    if (observed_order != "" && observed_order != order)
        reject("observed execution order differs from inventory")
    count = split(order, stages, " ")
    for (i = 1; i <= count; i++) {
        for (j = i; j <= count; j++) {
            expected[stages[i] " -> " stages[j]] = 1
        }
    }
}

function trim(text) {
    sub(/^[[:space:]]+/, "", text)
    sub(/[[:space:]]+$/, "", text)
    return text
}

function reject(message) {
    print "composition matrix: " message > "/dev/stderr"
    failed = 1
}

/^[|]/ && trim($2) == "Earlier pass" && trim($3) == "Executable function" {
    if (++headers > 1) reject("duplicate table")
    in_table = 1
    next
}

!/^\|/ { in_table = 0 }
in_table && trim($2) !~ /^-+$/ {
    key = trim($2) " -> " trim($3)
    gsub(/`/, "", key)
    status = trim($4)
    if (NF != 6 || !(key in expected)) reject("unexpected pair " key)
    if (++seen[key] > 1) reject("duplicate pair " key)
    if (status !~ /^(open|proved|consumed-by-layout|assumed)$/) reject("invalid status for " key)
    if (trim($5) == "" || (status == "assumed" && trim($5) !~ /^contract: [^ ]/))
        reject("missing evidence or named contract for " key)
}

END {
    for (key in expected) {
        if (!(key in seen)) reject("missing pair " key)
    }
    exit failed
}
