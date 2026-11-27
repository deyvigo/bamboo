# Bamboo's zsh integration: the hooks. Loaded once per shell, either injected or by hand.
[[ -z "${BAMBOO_SHELL_INTEGRATION-}" ]] || 'builtin' 'return' 0
'builtin' 'typeset' -g BAMBOO_SHELL_INTEGRATION=1
