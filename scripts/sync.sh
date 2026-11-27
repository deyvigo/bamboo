#!/bin/sh
# Draws a screen line by line, slowly, first inside a synchronized update (?2026) and
# then without one. Run it inside Bamboo: the first screen must appear all at once after
# about a second, the second one line by line.
#   scripts/sync.sh

draw() {
    printf '\033[H\033[2J'
    i=1
    while [ "$i" -le 20 ]; do
        printf 'line %2d  %s\r\n' "$i" "$1"
        sleep 0.05
        i=$((i + 1))
    done
}

printf '\033[?2026h'
draw 'synchronized: all at once'
printf '\033[?2026l'
sleep 2
draw 'not synchronized: line by line'
