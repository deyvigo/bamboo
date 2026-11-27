#!/bin/sh
# Enters and leaves the alternate screen the way vim, less and man do. Run it inside
# Bamboo; each step says what you should see, and Enter moves on.
#   scripts/alt-screen.sh

esc=$(printf '\033')
rows=$(stty size | cut -d' ' -f1)

wait_key() {
    printf '%s[%s;1H%s[K-- %s. Press Enter --' "$esc" "$rows" "$esc" "$1"
    read -r _
}

clear
printf 'NORMAL SCREEN: this text and the prompt must come back after every step.\n'
printf 'It has two lines, and the cursor is at the end of the second one: '

# 1. ?1049 (vim, less, man): save the cursor, blank screen, restore on leaving.
printf '%s[?1049h%s[2J%s[1;1H' "$esc" "$esc" "$esc"
printf 'ALTERNATE SCREEN (?1049)\n\nThe normal screen is hidden behind this one.'
wait_key "1: only this screen is visible; Enter goes back"
printf '%s[?1049l' "$esc"
printf '\n[1] back on the normal screen, the cursor was where it was: '

# 2. ?1047 and ?47: switch without saving the cursor.
printf '%s[?1047h%s[2J%s[1;1H' "$esc" "$esc" "$esc"
printf 'ALTERNATE SCREEN (?1047)'
wait_key "2: a blank alternate screen again, not the previous text"
printf '%s[?1047l' "$esc"
printf '\n[2] back again: '

# 3. An application that leaves a scrolling region behind must not break the shell.
printf '%s[?1049h%s[2J%s[3;6r' "$esc" "$esc" "$esc"
printf '%s[1;1HThis application sets a region and leaves without clearing it.' "$esc"
wait_key "3: leaves without resetting the region"
printf '%s[?1049l' "$esc"
printf '\n[3] the lines below must scroll the whole screen, header included:\n'
i=1
while [ "$i" -le $((rows + 3)) ]; do
    printf 'line %s\n' "$i"
    i=$((i + 1))
done
printf 'done. The first lines of this output went up into the normal screen.\n'
