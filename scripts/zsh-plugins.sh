#!/bin/sh
# Opens zsh with a set of plugins and themes, in a sandbox that never reads or writes the
# user's own files (~/.zshrc, ~/.zshenv, ~/.p10k.zsh, ~/.cache). Everything lives in
# $TMPDIR/bamboo-zsh-plugins: the clones are kept between runs, `clean` removes it all.
# Run it inside Bamboo.
#   scripts/zsh-plugins.sh omz     oh-my-zsh + powerlevel10k (instant prompt), git, vi-mode,
#                                  fzf-tab, zsh-autosuggestions, zsh-syntax-highlighting
#   scripts/zsh-plugins.sh zinit   zinit + powerlevel10k (instant prompt), fzf-tab,
#                                  zsh-autosuggestions, zsh-syntax-highlighting, zsh-vi-mode
#   scripts/zsh-plugins.sh clean   removes the sandbox

set -eu

root="${TMPDIR:-/tmp}"
root="${root%/}/bamboo-zsh-plugins"
src="$root/src"

usage() {
    sed -n '6,9p' "$0" | sed 's/^# *//'
    exit 2
}

[ $# -eq 1 ] || usage
setup=$1

case "$setup" in
    clean)
        rm -rf "$root"
        echo "removed $root"
        exit 0
        ;;
    omz | zinit) ;;
    *) usage ;;
esac

command -v git >/dev/null || { echo "git is needed to fetch the plugins" >&2; exit 1; }
command -v fzf >/dev/null || echo "note: fzf is not installed; fzf-tab will not open (brew install fzf)" >&2

# clone NAME URL: a shallow clone into $src/NAME, once.
clone() {
    if [ ! -d "$src/$1" ]; then
        git clone --quiet --depth 1 "$2" "$src/$1"
    fi
}

mkdir -p "$src"
clone powerlevel10k https://github.com/romkatv/powerlevel10k.git

dir="$root/$setup"
mkdir -p "$dir/cache"
cp "$src/powerlevel10k/config/p10k-lean.zsh" "$dir/.p10k.zsh"
: >"$dir/.zshenv"

# The instant prompt of powerlevel10k goes first, as its wizard writes it.
instant='if [[ -r "${XDG_CACHE_HOME}/p10k-instant-prompt-${(%):-%n}.zsh" ]]; then
  source "${XDG_CACHE_HOME}/p10k-instant-prompt-${(%):-%n}.zsh"
fi
HISTFILE="$ZDOTDIR/.zsh_history"
HISTSIZE=1000
SAVEHIST=1000'

case "$setup" in
    omz)
        clone ohmyzsh https://github.com/ohmyzsh/ohmyzsh.git
        clone fzf-tab https://github.com/Aloxaf/fzf-tab.git
        clone zsh-autosuggestions https://github.com/zsh-users/zsh-autosuggestions.git
        clone zsh-syntax-highlighting https://github.com/zsh-users/zsh-syntax-highlighting.git
        mkdir -p "$dir/custom/themes" "$dir/custom/plugins"
        ln -sfn "$src/powerlevel10k" "$dir/custom/themes/powerlevel10k"
        for plugin in fzf-tab zsh-autosuggestions zsh-syntax-highlighting; do
            ln -sfn "$src/$plugin" "$dir/custom/plugins/$plugin"
        done
        cat >"$dir/.zshrc" <<EOF
$instant
export ZSH="$src/ohmyzsh"
ZSH_CUSTOM="$dir/custom"
ZSH_CACHE_DIR="$dir/cache/ohmyzsh"
ZSH_COMPDUMP="$dir/.zcompdump"
ZSH_THEME="powerlevel10k/powerlevel10k"
zstyle ':omz:update' mode disabled
VI_MODE_SET_CURSOR=true
plugins=(git vi-mode fzf-tab zsh-autosuggestions zsh-syntax-highlighting)
source "\$ZSH/oh-my-zsh.sh"
source "\$ZDOTDIR/.p10k.zsh"
EOF
        ;;
    zinit)
        clone zinit https://github.com/zdharma-continuum/zinit.git
        cat >"$dir/.zshrc" <<EOF
$instant
typeset -A ZINIT
ZINIT[HOME_DIR]="$dir/zinit"
ZINIT[ZCOMPDUMP_PATH]="$dir/.zcompdump"
source "$src/zinit/zinit.zsh"
autoload -Uz compinit && compinit -d "$dir/.zcompdump"
zinit ice depth=1; zinit light romkatv/powerlevel10k
zinit light Aloxaf/fzf-tab
zinit light zsh-users/zsh-autosuggestions
ZVM_INIT_MODE=sourcing
zinit ice depth=1; zinit light jeffreytse/zsh-vi-mode
zinit light zsh-users/zsh-syntax-highlighting
source "\$ZDOTDIR/.p10k.zsh"
EOF
        ;;
esac

echo "zsh with $setup in $dir (exit to come back)"
cd "$HOME"
exec env -i \
    HOME="$HOME" USER="${USER:-}" LOGNAME="${LOGNAME:-}" PATH="$PATH" SHELL=/bin/zsh \
    TERM="${TERM:-xterm-256color}" COLORTERM="${COLORTERM:-}" \
    TERM_PROGRAM="${TERM_PROGRAM:-}" TERM_PROGRAM_VERSION="${TERM_PROGRAM_VERSION:-}" \
    LANG="${LANG:-en_US.UTF-8}" RUST_LOG="${RUST_LOG:-}" \
    ZDOTDIR="$dir" XDG_CACHE_HOME="$dir/cache" \
    zsh -i
