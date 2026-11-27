#!/bin/sh
# Dumps a lot of text at once, to check that the window stays responsive. Run it inside Bamboo.
#   scripts/dump.sh [MB]      default 200
#
# While it runs, look for: ctrl+c stops it in under a second; the wheel and cmd+Home /
# cmd+End still scroll; closing the window closes it; the text on screen keeps moving
# instead of freezing and then jumping to the end.

mb=${1:-200}
esc=$(printf '\033')
awk -v mb="$mb" -v esc="$esc" 'BEGIN {
    total = mb * 1024 * 1024
    short = "line of text"
    long = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud"
    for (i = 0; n < total; i++) {
        text = (i % 3 == 0) ? long : short
        line = esc "[3" (i % 8) "m" i " " text esc "[0m\n"
        printf "%s", line
        n += length(line)
    }
}'
