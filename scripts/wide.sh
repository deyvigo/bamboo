#!/bin/sh
# Prints wide characters (CJK, emoji), symbols and Nerd Font icons, to try the double
# width and the fallback fonts without having to type or paste them. Run it inside Bamboo.
#   scripts/wide.sh
#
# Every line that has "|" marks puts them at the same column in both lines of a pair:
# if the wide characters take two cells each, the bars line up.

esc=$(printf '\033')

echo "Alignment (each pair of lines must have its bars in the same column):"
echo "12345678901234567890|"
echo "漢字漢字漢字漢字漢字|"
echo "1234567890123456789012|"
echo "한글한글한글한글한글ab|"
echo "123456789012345678901234|"
echo "😀😀😀😀😀😀😀😀😀😀😀😀|"
echo

echo "CJK:     漢字 日本語 中文 かな カナ"
echo "Hangul:  한글 안녕하세요"
echo "Mixed:   abc漢def字ghi"
echo

echo "Emoji:   😀 😎 🚀 🔥 🎉 👍 🐱 🌈 🍕 ⚡ ⭐ ✅ ❌"
echo "Symbols: → ← ↑ ↓ ✓ ✗ ❤ ★ ☆ ● ○ ◆ ▲ ▶ ≠ ≤ ≥ ∞ √"
echo

# Nerd Font icons (private use area) and Powerline separators, written as bytes so the
# script does not depend on how the shell reads \u escapes.
printf 'Nerd:    \356\202\260 \356\202\262 \357\200\225 \357\201\274 \357\204\241 \356\234\245 \357\202\233\n'
echo "         (Powerline arrows, a house, a folder, a terminal, a branch, GitHub:"
echo "          they need a Nerd Font in font-family)"
echo

echo "Ligatures next to wide characters:"
echo "-> => != === 漢 >= <= |> 😀 <!--"
echo

echo "A wide character in the last column (it goes to the next line):"
# stty reads the size from the terminal on its input (tput cannot inside $(...)).
set -- $(stty size 2>/dev/null)
cols=${2:-80}
i=1
line=""
while [ "$i" -lt "$cols" ]; do
    line="${line}."
    i=$(( i + 1 ))
done
printf '%s漢|\n' "$line"
echo

echo "Overwriting half of a wide character (the other half must go blank):"
printf '漢字%s[3Dx|\n' "$esc"          # the cursor is on the second half of 漢
printf '漢字%s[2Dx|\n' "$esc"          # on the first half of 字
printf '漢字漢%s[5D%s[2X|\n' "$esc" "$esc"   # ECH over the second half of 漢 and the first of 字
printf '漢字漢%s[5D%s[1@|\n' "$esc" "$esc"   # ICH inside 漢 pushes the rest to the right
printf '漢字漢%s[5D%s[1P|\n' "$esc" "$esc"   # DCH inside 漢 pulls the rest to the left
echo

echo "Cursor over a wide character: it must cover both cells of 漢 (try the shapes with"
echo "scripts/cursor.sh too). Press Enter to finish."
printf '漢字 😀 abc%s[10D' "$esc"
read -r _
echo
