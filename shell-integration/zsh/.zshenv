# Bamboo's zsh integration, injected through ZDOTDIR. It puts ZDOTDIR back as it was and
# loads the user's .zshenv; zsh then reads .zprofile, .zshrc and .zlogin from the user's
# ZDOTDIR on its own. Quoted commands skip aliases and `builtin` skips functions.
if [[ -n "${BAMBOO_ZSH_ZDOTDIR+X}" ]]; then
    'builtin' 'export' ZDOTDIR="$BAMBOO_ZSH_ZDOTDIR"
    'builtin' 'unset' 'BAMBOO_ZSH_ZDOTDIR'
else
    'builtin' 'unset' 'ZDOTDIR'
fi

# At the top level, not in a function, so what the user's file defines stays global.
# zsh reads $ZDOTDIR/.zshenv even when ZDOTDIR is empty, and $HOME/.zshenv when unset.
# An error in it stops the rest of this file as it stops the rest of zsh's startup, so
# a broken .zshenv behaves as without Bamboo.
'builtin' 'typeset' _bamboo_file="${ZDOTDIR-$HOME}/.zshenv"
[[ ! -r "$_bamboo_file" ]] || 'builtin' 'source' '--' "$_bamboo_file"
if [[ -o 'interactive' ]]; then
    _bamboo_file="${${(%):-%x}:A:h}/bamboo.zsh"
    [[ ! -r "$_bamboo_file" ]] || 'builtin' 'source' '--' "$_bamboo_file"
fi
'builtin' 'unset' '_bamboo_file'
