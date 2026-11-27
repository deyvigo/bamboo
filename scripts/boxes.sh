#!/bin/sh
# Prints box drawing, block elements and Powerline separators, to check that they fit
# the cell and join without gaps. Run it inside Bamboo.
#   scripts/boxes.sh
#
# Look for: no gaps or bites in the lines and corners, the double lines joining as in
# the key below, the dashes keeping their rhythm, and the blocks and triangles with
# straight, clean edges.

esc=$(printf '\033')

echo "Boxes (light, heavy, double and mixed):"
echo "┌─────┬─────┐  ┏━━━━━┳━━━━━┓  ╔═════╦═════╗  ┍━━━━━┯━━━━━┑  ╒═════╤═════╕"
echo "│     │     │  ┃     ┃     ┃  ║     ║     ║  │     │     │  │     │     │"
echo "├─────┼─────┤  ┣━━━━━╋━━━━━┫  ╠═════╬═════╣  ┝━━━━━┿━━━━━┥  ╞═════╪═════╡"
echo "│     │     │  ┃     ┃     ┃  ║     ║     ║  │     │     │  │     │     │"
echo "└─────┴─────┘  ┗━━━━━┻━━━━━┛  ╚═════╩═════╝  ┕━━━━━┷━━━━━┙  ╘═════╧═════╛"
echo
echo "Rounded corners and diagonals:"
echo "╭─────╮  ╭──╮  ╱╲╱╲╱╲  ╳╳╳╳╳╳"
echo "│     │  │  │  ╲╱╲╱╲╱  ╳╳╳╳╳╳"
echo "╰─────╯  ╰──╯  ╱╲╱╲╱╲  ╳╳╳╳╳╳"
echo
echo "Dashes (the rhythm must go on from one cell to the next):"
echo "┄┄┄┄┄┄┄┄ ┅┅┅┅┅┅┅┅ ┈┈┈┈┈┈┈┈ ┉┉┉┉┉┉┉┉ ╌╌╌╌╌╌╌╌ ╍╍╍╍╍╍╍╍"
echo "Vertical ones, in three rows:"
printf '┆ ┇ ┊ ┋ ╎ ╏\n┆ ┇ ┊ ┋ ╎ ╏\n┆ ┇ ┊ ┋ ╎ ╏\n'
echo
echo "Stubs and crossings (a light line meeting a heavy one, and a double one):"
echo "╴╶ ╸╺ ╼╾ ╵╷ ╹╻ ╽╿ ┽┾ ╀╁ ╃╄ ╅╆ ╇╈ ╉╊ ╒╓ ╕╖ ╘╙ ╛╜ ╞╟ ╡╢ ╤╥ ╧╨ ╪╫"
echo
echo "Blocks (two stacked rows must show no seam):"
echo "▀▀▀▀▀▀▀▀ ▄▄▄▄▄▄▄▄ ████████ ▌▌▌▌▌▌▌▌ ▐▐▐▐▐▐▐▐ ░░░░░░░░ ▒▒▒▒▒▒▒▒ ▓▓▓▓▓▓▓▓"
echo "▀▀▀▀▀▀▀▀ ▄▄▄▄▄▄▄▄ ████████ ▌▌▌▌▌▌▌▌ ▐▐▐▐▐▐▐▐ ░░░░░░░░ ▒▒▒▒▒▒▒▒ ▓▓▓▓▓▓▓▓"
echo "▁▂▃▄▅▆▇█ ▏▎▍▌▋▊▉█ ▔ ▕ ▖▗▘▙▚▛▜▝▞▟"
echo
echo "A bar chart made of eighths:"
echo "▁▂▃▄▅▆▇█▇▆▅▄▃▂▁"
echo

# Powerline separators, written as bytes so the script does not depend on how the shell
# reads \u escapes: U+E0B0 to U+E0B7.
echo "Powerline (the triangles must fill the height of the line and touch the next row):"
printf "${esc}[37;44m main ${esc}[34;42m\356\202\260${esc}[30;42m ~/dev ${esc}[32;41m\356\202\260${esc}[37;41m ok ${esc}[31;49m\356\202\260${esc}[0m\n"
printf "${esc}[31;49m\356\202\262${esc}[37;41m ok ${esc}[32;41m\356\202\262${esc}[30;42m ~/dev ${esc}[34;42m\356\202\262${esc}[37;44m main ${esc}[0m\n"
printf "${esc}[34;49m\356\202\264${esc}[37;44m rounded ${esc}[34;49m\356\202\266${esc}[0m   "
printf "${esc}[34m\356\202\261 \356\202\263 \356\202\265 \356\202\267${esc}[0m  (outlines: right and left arrows, right and left half circles)\n"
echo
echo "Stacked, the same triangle in two rows: each fills its row and they meet at the left edge:"
printf "${esc}[34m\356\202\260${esc}[0m\n${esc}[34m\356\202\260${esc}[0m\n"
echo
echo "Press Enter to finish."
read -r _
