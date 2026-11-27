#!/bin/sh
# Checks the keys, mouse and focus reports one by one. Each step turns a mode on, asks
# you to do something (press a key, click, scroll, change window) and compares the bytes
# that arrive with what Bamboo should send. You have 10 seconds per step, and about a
# second of quiet is needed before each prompt. Run it inside
# Bamboo. ESC is shown as ^[.
#   scripts/keys.sh [filter]
# With a filter, only the steps whose name contains it run (scripts/keys.sh shift).
FILTER=$1

# step LABEL SETUP TEARDOWN PROMPT EXPECTED [contains|none]: sends SETUP (a printf
# format), shows PROMPT, reads what the terminal sends and sends TEARDOWN. With
# "contains", the reply only has to include EXPECTED (a drag, for example, also reports
# the press); with "none", nothing must arrive.
step() {
    case "$1" in *"$FILTER"*) ;; *) return ;; esac
    printf '%s\n' "$1"
    printf "$2"
    saved=$(stty -g)
    # Trackpad inertia and late events from the previous step are thrown away: wait
    # until nothing has arrived for a second before asking for the action.
    stty raw -echo min 0 time 10
    while [ -n "$(dd bs=1 count=64 2>/dev/null | od -An -c | tr -d ' \n')" ]; do :; done
    printf '   -> %s ... ' "$4"
    stty raw -echo min 0 time 100
    first=$(dd bs=1 count=1 2>/dev/null | cat -v)
    stty raw -echo min 0 time "${REST:-15}"
    rest=$(dd bs=1 count=128 2>/dev/null | cat -v)
    stty "$saved"
    printf "$3"
    reply="$first$rest"
    result=DIFF
    if [ "$6" = none ]; then
        [ -z "$reply" ] && result=ok
    elif [ "$6" = contains ]; then
        case "$reply" in *"$5"*) result=ok ;; esac
    elif [ "$reply" = "$5" ]; then
        result=ok
    fi
    printf '\n%-4s got: %s\n' "$result" "${reply:-(nothing)}"
    if [ "$result" = DIFF ]; then
        printf '     expected: %s\n' "$5"
    fi
}

step "arrows, normal" '' '' "press the up arrow" '^[[A'
step "arrows, DECCKM" '\033[?1h' '\033[?1l' "press the up arrow" '^[OA'
step "keypad, normal" '' '' "press 5 on the numeric keypad" '5'
step "keypad, DECKPAM" '\033=' '\033>' "press 5 on the numeric keypad" '^[Ou'
step "Home" '' '' "press Home (fn+left on a laptop)" '^[[H'
step "Home, DECCKM" '\033[?1h' '\033[?1l' "press Home" '^[OH'
step "Delete" '' '' "press forward Delete (fn+backspace)" '^[[3~'
step "PageUp" '' '' "press PageUp (fn+up)" '^[[5~'
step "F10" '' '' "press F10 (with fn if needed)" '^[[21~'
step "mouse click, SGR" '\033[?1000h\033[?1006h' '\033[?1006l\033[?1000l' "click once" '^[[<0;' contains
step "mouse drag, SGR" '\033[?1002h\033[?1006h' '\033[?1006l\033[?1002l' "press, drag across cells and release" '^[[<32;' contains
step "mouse wheel, SGR" '\033[?1000h\033[?1006h' '\033[?1006l\033[?1000l' "scroll up once" '^[[<64;' contains
step "mouse click, normal" '\033[?1000h' '\033[?1000l' "click once near the top left" '^[[M' contains
step "shift skips the report" '\033[?1000h\033[?1006h' '\033[?1006l\033[?1000l' "click with shift held (nothing should arrive)" '' none
step "wheel as arrows, alt screen" '\033[?1049h' '\033[?1049l' "scroll up once" '^[[A' contains
step "wheel, main screen" '' '' "scroll up once (nothing should arrive)" '' none
REST=100 step "focus" '\033[?1004h' '\033[?1004l' "click another window, then come back (within 10 s)" '^[[O^[[I'

printf '\nDone.\n'
