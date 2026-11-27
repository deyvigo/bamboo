# Diseño H8.3

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/diseno.md), [H7.4](../H7.4-send-text/spec.md) (la otra acción con argumento).

## Dónde se engancha
```
bamboo-input  Action::{NextTab, PreviousTab, GotoTab(u16)}                     R1, R2
            parse_keybind: "goto_tab" con argumento → parse_tab_number         R2
            Display: goto_tab:N; actions(): goto_tab:<n> tras previous_tab     R2
            action_rank: 2 × posición; goto_tab = 2 × previous_tab + 1         R2
            defaults: cmd+shift+], cmd+shift+[, cmd+1..9                        R3
bamboo-ui     Tabs::next_index, previous_index, index_at                        R4
bamboo-app    apply_action → activate_tab(índice)                                R5
```

## `bamboo-input`
- `goto_tab` se lee como `send_text`: antes de buscar en `ACTIONS`, porque lleva argumento. El número admite espacios alrededor (`goto_tab: 3`), como el resto de la línea.
- **Orden de los listados.** `action_rank` pasa a dar el doble de la posición en `ACTIONS`, para que `goto_tab` quepa justo después de `previous_tab` (posición impar) y `send_text` siga al final. Dentro de `goto_tab`, la clave de orden secundaria es `N` (como el texto lo es para `send_text`), así que `cmd+1` … `cmd+9` salen en orden.

## `bamboo-app`
`activate_tab(index)` ya existe (H8.1) y no hace nada con la activa. Las tres acciones solo calculan el índice con `Tabs`.

## Alternativas descartadas
- **`goto_tab:N` sin efecto si no existe**: decisión 2.
- **`goto_tab` como 9 acciones sin argumento** (`goto_tab_1`…): el diseño de `atajos.md` ya usa `goto_tab:N`.
