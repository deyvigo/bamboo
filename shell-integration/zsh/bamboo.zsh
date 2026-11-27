# Bamboo's zsh integration: the hooks. Loaded once per shell, either injected or by hand.
[[ -z "${BAMBOO_SHELL_INTEGRATION-}" ]] || 'builtin' 'return' 0
'builtin' 'typeset' -g BAMBOO_SHELL_INTEGRATION=1

# The current directory as OSC 7, so a new tab can start there: before each prompt and,
# from the first prompt on, on each change. Not while the startup files run, as output
# then trips the instant prompt of powerlevel10k. Bytes outside a safe set are
# percent-encoded, UTF-8 byte by byte.
_bamboo_report_pwd() {
    'builtin' 'emulate' -L zsh -o extended_glob
    'builtin' 'local' LC_ALL=C
    'builtin' 'printf' '\e]7;file://%s%s\e\\' "$HOST" \
        "${PWD//(#m)[^A-Za-z0-9\/._~-]/%${(l:2::0:)$(( [##16] #MATCH ))}}"
}

_bamboo_precmd() {
    _bamboo_report_pwd
    (( ${chpwd_functions[(Ie)_bamboo_report_pwd]} )) || chpwd_functions+=(_bamboo_report_pwd)
}

# Plain assignments rather than add-zsh-hook: no alias or function can get in their way.
(( ${precmd_functions[(Ie)_bamboo_precmd]} )) || precmd_functions+=(_bamboo_precmd)
