#!/bin/sh
# Prints test patterns for colors and text styles. Run it inside Bamboo.
#   scripts/colors.sh

esc=$(printf '\033')
reset="${esc}[0m"

echo "16 colors (normal, then bright):"
for c in 0 1 2 3 4 5 6 7; do printf '%s[4%dm  ' "$esc" "$c"; done
printf '%s\n' "$reset"
for c in 0 1 2 3 4 5 6 7; do printf '%s[10%dm  ' "$esc" "$c"; done
printf '%s\n\n' "$reset"

echo "256 colors (16-231 cube, 232-255 grays):"
for c in $(seq 16 231); do
    printf '%s[48;5;%dm ' "$esc" "$c"
    [ $(( (c - 15) % 36 )) -eq 0 ] && printf '%s\n' "$reset"
done
for c in $(seq 232 255); do printf '%s[48;5;%dm  ' "$esc" "$c"; done
printf '%s\n\n' "$reset"

echo "Truecolor gradient (38;2 and 48;2):"
i=0
while [ "$i" -lt 76 ]; do
    v=$(( i * 255 / 75 ))
    printf '%s[48;2;%d;%d;%dm ' "$esc" "$v" $(( 255 - v )) $(( v / 2 ))
    i=$(( i + 1 ))
done
printf '%s\n' "$reset"
i=0
while [ "$i" -lt 76 ]; do
    v=$(( i * 255 / 75 ))
    printf '%s[38;2;%d;%d;%dm#' "$esc" "$v" $(( 255 - v )) $(( v / 2 ))
    i=$(( i + 1 ))
done
printf '%s\n\n' "$reset"

echo "Styles:"
printf '%s[1mbold%s %s[2mdim%s %s[3mitalic%s %s[7minverse%s %s[8mhidden%s(hidden) %s[9mstrike%s\n' \
    "$esc" "$reset" "$esc" "$reset" "$esc" "$reset" "$esc" "$reset" "$esc" "$reset" "$esc" "$reset"
printf '%s[4msingle%s %s[21mdouble%s %s[4:3mcurly%s %s[4:4mdotted%s %s[4:5mdashed%s\n' \
    "$esc" "$reset" "$esc" "$reset" "$esc" "$reset" "$esc" "$reset" "$esc" "$reset"
printf '%s[4:3;58;2;255;80;80mcurly red%s %s[4;58;5;2mgreen (58;5;2)%s %s[1;3;4;9;31mall together%s\n' \
    "$esc" "$reset" "$esc" "$reset" "$esc" "$reset"
printf '%s[44m%s[K background color erase: this whole line is blue%s\n' "$esc" "$esc" "$reset"
