#!/bin/sh
# Sends the queries a program can make to the terminal (device attributes, cursor
# position, size, colors) and compares the reply with what Bamboo should answer. Run it
# inside Bamboo. ESC is shown as ^[ and BEL as ^G.
#   scripts/queries.sh

size=$(stty size)
rows=${size% *}
cols=${size#* }

# ask LABEL QUERY EXPECTED [prefix]: sends QUERY (a printf format), reads the reply with
# a 0.3 s timeout and says whether it matches EXPECTED (or starts with it, for "prefix").
# The cursor is saved before the query and restored after the reply (DECSC/DECRC), so
# queries that move it do not overwrite the lines already printed.
ask() {
    saved=$(stty -g)
    stty raw -echo min 0 time 3
    printf '\0337'
    printf "$2"
    reply=$(dd bs=1 count=64 2>/dev/null | cat -v)
    stty "$saved"
    printf '\0338'
    result=DIFF
    if [ "$4" = prefix ]; then
        case "$reply" in "$3"*) result=ok ;; esac
    elif [ "$reply" = "$3" ]; then
        result=ok
    fi
    printf '%-4s %-26s reply: %s\n' "$result" "$1" "${reply:-(none)}"
    if [ "$result" = DIFF ]; then
        printf '     expected: %s\n' "${3:-(none)}"
    fi
}

ask "DA1  CSI c" '\033[c' '^[[?62;22c'
ask "DA1  CSI 0 c" '\033[0c' '^[[?62;22c'
ask "DA2  CSI > c" '\033[>c' '^[[>1;10;0c'
ask "XTVERSION  CSI > q" '\033[>q' '^[P>|Bamboo ' prefix
ask "DSR  CSI 5 n" '\033[5n' '^[[0n'
ask "CPR  CSI 6 n at 5;10" '\033[5;10H\033[6n' '^[[5;10R'
ask "size  CSI 18 t" '\033[18t' "^[[8;$rows;${cols}t"
ask "size  CSI 19 t" '\033[19t' "^[[9;$rows;${cols}t"
ask "pixels  CSI 14 t" '\033[14t' '^[[4;' prefix
ask "cell  CSI 16 t" '\033[16t' '^[[6;' prefix
ask "OSC 10 ? (BEL)" '\033]10;?\007' '^[]10;rgb:' prefix
ask "OSC 11 ? (BEL)" '\033]11;?\007' '^[]11;rgb:' prefix
ask "OSC 11 ? (ST)" '\033]11;?\033\\' '^[]11;rgb:' prefix
ask "DECRQM  ?7 (wrap, set)" '\033[?7$p' '^[[?7;1$y'
ask "DECRQM  ?2026 (sync, reset)" '\033[?2026$p' '^[[?2026;2$y'
ask "DECRQM  ?2026 while set" '\033[?2026h\033[?2026$p\033[?2026l' '^[[?2026;1$y'
ask "DECRQM  ?9999 (unknown)" '\033[?9999$p' '^[[?9999;0$y'
ask "DECRQM  20 (LNM, reset)" '\033[20$p' '^[[20;2$y'
ask "no reply  CSI 1 c" '\033[1c' ''
ask "no reply  CSI 22;0 t" '\033[22;0t' ''
printf '\n14t and 16t depend on the window: the reply is the text area and the cell in pixels.\n'
printf 'OSC 10 and 11 depend on the configuration: the reply is its foreground and background\n(c0c0/caca/f5f5 and 1a1a/1b1b/2626 with the default theme).\n'
