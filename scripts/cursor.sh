#!/bin/sh
# Cycles through the cursor styles that DECSCUSR (CSI Ps SP q) can ask for. Run it
# inside Bamboo and watch the cursor at the end of each line.
#   scripts/cursor.sh [seconds per style, default 3]

pause=${1:-3}
esc=$(printf '\033')

show() {
    printf '%s[%s q' "$esc" "$1"
    printf '%-34s' "$2"
    sleep "$pause"
    printf '\n'
}

show 0 "0  default (blinking block)"
show 1 "1  blinking block"
show 2 "2  steady block"
show 3 "3  blinking underline"
show 4 "4  steady underline"
show 5 "5  blinking bar"
show 6 "6  steady bar"

printf 'Hidden cursor for %ss (CSI ?25l)...' "$pause"
printf '%s[?25l' "$esc"
sleep "$pause"
printf '%s[?25h\n' "$esc"

printf '%s[0 q' "$esc"
echo "Done. Switch to another window to see the hollow outline, and type to see that it stops blinking."
