#!/bin/sh
# Measures the memory of a running Bamboo with `footprint` twice: first with its window in
# focus, then out of focus. Each measurement waits 5 s, time to focus the window or to
# leave it in the background.
#   scripts/script-fp.sh [TITLE]
#
# TITLE says what is special about the test, e.g.
#   scripts/script-fp.sh "one tab, no spaces"

measure() {
    echo "-- $1: measuring in 5 s --"
    sleep 5
    pid=$(pgrep -x bamboo | head -n 1)
    if [ -z "$pid" ]; then
        echo "bamboo is not running" >&2
        exit 1
    fi
    footprint "$pid" | grep -E "Footprint:|graphics|MALLOC|IOSurface|phys_footprint"
    echo
}

[ -n "$1" ] && echo "== $1 ==" && echo
measure "in focus (bring Bamboo to the front)"
measure "out of focus (switch to another app)"
