#!/bin/sh
# Prints text to try selecting, copying and pasting. Run it inside Bamboo.
#   scripts/select.sh            sample text: words, paths, ligatures, wide characters
#   scripts/select.sh long       300 lines, to select across the history while scrolling
#   scripts/select.sh paste      shows the bytes a paste sends; plain paste (no ?2004)
#   scripts/select.sh bracketed  the same with bracketed paste on (?2004): the paste
#                                arrives between ESC[200~ and ESC[201~
#
# Look for:
#  - dragging selects; a click without dragging selects nothing and clears the selection;
#    a double click takes a word (a path or --flag is one word), a triple click a row;
#  - a selection that cuts through `->` or `=>` draws that ligature apart; one that takes
#    all of it, or none, leaves it whole;
#  - cmd+c copies (paste it in another app: rows are joined with new lines, no blanks at
#    the end); ctrl+c still interrupts; cmd+v pastes;
#  - dragging above or below the text moves the view a row per mouse movement;
#  - typing a key clears the selection;
#  - shift+arrows grow an existing selection by a cell or a row;
#  - `paste` with several lines asks first (paste-warn-lines) only in `paste`; `bracketed` never asks;
#  - in vim with `:set mouse=a`, shift+drag selects and a plain drag goes to vim.

esc=$(printf '\033')

case "$1" in
long)
    i=1
    while [ "$i" -le 300 ]; do
        printf '%4d  select across the history, line %d -> done\n' "$i" "$i"
        i=$((i + 1))
    done
    exit 0
    ;;
paste | bracketed)
    [ "$1" = bracketed ] && printf '%s[?2004h' "$esc"
    file=$(mktemp)
    trap 'printf "%s[?2004l" "$esc"; stty sane; rm -f "$file"' EXIT INT TERM
    echo "Paste something. The first chunk that arrives is shown as text, then its bytes are counted."
    stty raw -echo
    dd bs=4096 count=1 of="$file" 2>/dev/null
    stty sane
    echo
    # A plain paste sends a return where the text had a line break: shown as a new line.
    # The brackets of ?2004 are shown as ^[[200~ and ^[[201~.
    tr '\r' '\n' <"$file" | sed "s/$esc/^[/g"
    echo
    printf -- '-- returns: %s, line feeds: %s, brackets: %s\n' \
        "$(tr -cd '\r' <"$file" | wc -c | tr -d ' ')" \
        "$(tr -cd '\n' <"$file" | wc -c | tr -d ' ')" \
        "$(grep -c "$esc\[200~" "$file" | sed 's/^0$/no/; s/^[1-9].*/yes/')"
    exit 0
    ;;
esac

cat <<TEXT
Words:      cd ~/dev/Bamboo-1.0 && git log --oneline --graph
Paths:      /usr/local/bin/bamboo  ./target/debug/bamboo  https://example.com/a?b=c#d
Ligatures:  a -> b   x => y   a != b   a == b   a >= b   <!--   ::   |>   ...
Wide:       日本語の文字と emoji 😀 and a wide 中 in the middle of the row
Spaces:     a   b     c
Long row:   $(printf 'abcdefghij%.0s' 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15)

Second paragraph, after a blank row.
The end.
TEXT
