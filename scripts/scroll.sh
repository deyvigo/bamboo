#!/bin/sh
# Prints numbered lines, to try the history: scroll back with the wheel, the trackpad,
# shift+PageUp / shift+PageDown (a page) and cmd+Home / cmd+End (top and bottom).
# Run it inside Bamboo.
#   scripts/scroll.sh [lines]       default 300
#   scripts/scroll.sh 20000         more than the default history (10 000 rows)
#                                   the history is capped by `scrollback-lines` (10 000)
#                                   first; to try `scrollback-limit` set `scrollback-lines =
#                                   1000000` and a low limit such as `scrollback-limit = 100KB`
#                                   (these short lines take about 15 bytes each once packed)
#   scripts/scroll.sh follow        keeps printing a line a second, to try reading
#                                   history while there is new output
#
# Look for: the first line of the history is the oldest one that fits; scrolling back
# and printing at the same time (`follow`) does not move what you are reading; typing
# any key goes back to the end; `vim` or `less` (the alternate screen) ignore the
# history and the keys go to them.

esc=$(printf '\033')

if [ "$1" = "follow" ]; then
    n=0
    echo "A line a second. Scroll back to read; the view must not move."
    while :; do
        n=$((n + 1))
        printf '%s  line %s of the follow test\n' "$(date +%T)" "$n"
        sleep 1
    done
fi

lines=${1:-300}
i=1
while [ "$i" -le "$lines" ]; do
    case $((i % 5)) in
    0) printf '%s[1;32m%6d%s[0m  a line with some color, number %d\n' "$esc" "$i" "$esc" "$i" ;;
    *) printf '%6d  a plain line of text, number %d\n' "$i" "$i" ;;
    esac
    i=$((i + 1))
done
echo "Done: $lines lines. The first ones are in the history."
