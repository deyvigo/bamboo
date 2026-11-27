#!/bin/sh
# Walks through scrolling regions and the modes that go with them. Run it inside Bamboo;
# each step says what you should see, and Enter moves on.
#   scripts/regions.sh

esc=$(printf '\033')
rows=$(stty size | cut -d' ' -f1)
cols=$(stty size | cut -d' ' -f2)

wait_key() {
    printf '%s[%s;1H%s[K-- %s. Press Enter --' "$esc" "$rows" "$esc" "$1"
    read -r _
}

# 1. Fixed header and footer, scrolling body.
printf '%s[2J%s[H' "$esc" "$esc"
printf 'HEADER: this line must never move'
printf '%s[%s;1HFOOTER: this line must never move' "$esc" "$((rows - 1))"
printf '%s[2;%sr%s[2;1H' "$esc" "$((rows - 2))" "$esc"
i=1
while [ "$i" -le $((rows * 2)) ]; do
    printf 'body line %s\n' "$i"
    i=$((i + 1))
done
printf '%s[r' "$esc"
wait_key "1: header and footer stayed, only the body scrolled"

# 2. Origin mode: addressing is relative to the region.
printf '%s[2J%s[4;9r%s[?6h' "$esc" "$esc" "$esc"
printf '%s[1;1HTOP OF THE REGION (row 4 of the screen)' "$esc"
printf '%s[99;1HBOTTOM OF THE REGION (row 9 of the screen)' "$esc"
printf '%s[?6l%s[r' "$esc" "$esc"
wait_key "2: two lines, on rows 4 and 9, none outside them"

# 3. Autowrap off: the text stays on one line.
printf '%s[2J%s[H' "$esc" "$esc"
printf '%s[?7l' "$esc"
line=$(printf '%*s' "$((cols + 20))" '' | tr ' ' '-')
printf '%sX' "$line"
printf '%s[?7h\n\nautowrap is on again: ' "$esc"
printf '%s' "$line"
wait_key "3: the first line is one row ending in X, the second wraps"

# 4. Save and restore the cursor and the color.
printf '%s[2J%s[5;10H%s[31m' "$esc" "$esc" "$esc"
printf '%s7' "$esc"
printf '%s[12;30H%s[0mfar away, in the default color' "$esc" "$esc"
printf '%s8<- restored, in red' "$esc"
printf '%s[0m' "$esc"
wait_key "4: red text at row 5, column 10; the far text in the default color"

# 5. Insert and delete lines inside a region.
printf '%s[2J%s[H' "$esc" "$esc"
for n in 1 2 3 4 5 6 7 8; do
    printf 'line %s\n' "$n"
done
printf '%s[3;6r%s[4;1H%s[L%s[1;1H' "$esc" "$esc" "$esc" "$esc"
printf '%s[r' "$esc"
printf '%s[10;1HInsert at row 4, region rows 3-6: line 3 stays, a blank row 4, lines 4 and 5 move down, line 6 is pushed out; lines 7 and 8 do not move.' "$esc"
wait_key "5: see the line above this message"

# 6. Selective erase keeps the protected text.
printf '%s[2J%s[H' "$esc" "$esc"
printf '%s[1"qPROTECTED%s[0"q and erasable' "$esc" "$esc"
printf '%s[2;1H%s[1"qPROTECTED%s[0"q and erasable' "$esc" "$esc" "$esc"
printf '%s[?2K' "$esc"
printf '%s[1;1H%s[2K' "$esc" "$esc"
printf '%s[4;1HRow 1 was erased with EL (everything). Row 2 was erased with DECSEL: only PROTECTED stays.' "$esc"
wait_key "6: row 1 empty, row 2 only PROTECTED"
printf '%s[2J%s[H' "$esc" "$esc"
