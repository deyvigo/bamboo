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

# The marks of OSC 133: where each prompt starts (A) and where the output of each command
# starts (C), to jump between prompts and select the output of a command. By the time
# precmd runs, zsh has drawn the `%` of PROMPT_SP and gone back to the start of the row of
# the prompt, so A lands on it.
_bamboo_precmd() {
    'builtin' 'printf' '\e]133;A\e\\'
    _bamboo_report_pwd
    (( ${chpwd_functions[(Ie)_bamboo_report_pwd]} )) || chpwd_functions+=(_bamboo_report_pwd)
}

_bamboo_preexec() {
    'builtin' 'printf' '\e]133;C\e\\'
}

# Plain assignments rather than add-zsh-hook: no alias or function can get in their way.
(( ${precmd_functions[(Ie)_bamboo_precmd]} )) || precmd_functions+=(_bamboo_precmd)
(( ${preexec_functions[(Ie)_bamboo_preexec]} )) || preexec_functions+=(_bamboo_preexec)
