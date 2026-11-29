#!/bin/sh
# Runs each phase of `bamboo-bench memory` under `leaks --atExit` and fails if any of them
# leaks (H12.2). `leaks` exits with 1 when it finds leaks; the whole report is then
# printed.
#   scripts/leaks-check.sh [path/to/bamboo-bench]
bench=${1:-target/release/bamboo-bench}
for phase in one-session per-session history open-close per-pane pane-open-close; do
    if report=$(leaks --atExit -- "$bench" memory-phase "$phase" 2>&1); then
        echo "$phase: $(echo "$report" | grep -E "leaks for")"
    else
        echo "$phase: leaks found" >&2
        echo "$report" >&2
        exit 1
    fi
done
