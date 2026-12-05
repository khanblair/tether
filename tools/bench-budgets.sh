#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
core_dir=$script_dir/../core
output=$(mktemp "${TMPDIR:-/tmp}/tether-budgets.XXXXXX")
status=0

cleanup() {
    rm -f "$output"
}

trap cleanup EXIT HUP INT TERM

run_bench() {
    package=$1
    bench=$2
    if ! cargo bench -p "$package" --bench "$bench" -- --iterations=10 --assert >>"$output" 2>&1; then
        status=1
    fi
}

(
    cd "$core_dir"
    run_bench tether-store budgets
    run_bench tether-workspace budgets
    run_bench tether-sandbox cold_start
    exit "$status"
) || status=$?

printf '%s\n' 'name | p50 | p95 | budget | result'
awk '
    /^budget / {
        name = $2
        p50 = $3
        p95 = $4
        budget = $5
        result = $6
        sub(/^p50=/, "", p50)
        sub(/^p95=/, "", p95)
        sub(/^budget=/, "", budget)
        print name " | " p50 " | " p95 " | " budget " | " result
    }
' "$output"

if [ "$status" -ne 0 ]; then
    cat "$output" >&2
fi
exit "$status"
