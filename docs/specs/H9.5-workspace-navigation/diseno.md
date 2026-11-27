# Diseño H9.5

Enlaces: [spec](spec.md), [H8.3](../H8.3-switch-tabs/diseno.md) (lo mismo para pestañas), [H9.1](../H9.1-window-list/diseno.md).

## Dónde se engancha
```
bamboo-input  Action::{NextWorkspace, PreviousWorkspace, GotoWorkspace(u16)}       R1, R2
            parse_keybind: "goto_workspace" con argumento → parse_position         R2
            KeybindError::WorkspaceNumber                                          R2
            Display: goto_workspace:N; actions(): goto_workspace:<n>               R2
            action_rank: goto_workspace = 2 × previous_workspace + 1               R2
            listado de atajos: N como clave secundaria, como goto_tab              R2
            defaults: cmd+alt+down/up, cmd+ctrl+1..9 (Linux: ctrl+alt+1..9)        R3
bamboo-ui     sin cambios: Tabs<WindowSlot> ya da la vuelta e index_at             R4
bamboo-app    apply_action → activate_window(índice)                               R5, R6
```

## `bamboo-input`
- **Acciones.** `NextWorkspace` y `PreviousWorkspace` entran en `ACTIONS` justo después de `close_workspace` y salen de `LATER_ACTIONS`, junto con `goto_workspace`. `GotoWorkspace(u16)` va junto a `GotoTab(u16)` en el `enum`.
- **Lectura.** `goto_workspace` se lee como `goto_tab`, antes de buscar en `ACTIONS`. El número se lee con la misma función, que pasa a llamarse `parse_position(argument, error)` y recibe el error que debe dar: `KeybindError::TabNumber` para `goto_tab` y una variante nueva, `KeybindError::WorkspaceNumber`, para `goto_workspace`. El mensaje de la nueva es el de R2.
- **Escritura.** `Display` escribe `goto_workspace:{n}`, como `goto_tab:{n}`.
- **Listados.** `actions()` añade `goto_workspace:<n>` justo después de `previous_workspace`. `action_rank` da a `GotoWorkspace` el lugar `2 × previous_workspace + 1`, como ya hace con `GotoTab`. En el listado de atajos, `GotoWorkspace(n)` usa `n` como clave secundaria, igual que `GotoTab(n)`, para que `cmd+ctrl+1` … `9` salgan en orden.
- **Atajos por defecto.**
  - Hacen falta las teclas `Down` y `Up` en el `use` de `defaults` (ya existen en `BindKey`, porque las flechas se pueden atar) y dos constantes nuevas de `BindMods`: `CMD_ALT` y, para Linux, `CTRL_ALT`. `CMD_CTRL` ya existe (la usa `toggle_fullscreen`).
  - `cmd+alt+down` y `cmd+alt+up` no llevan fila de Linux: la sustitución los deja en `ctrl+shift+alt+down` y `up`.
  - Las nueve filas de `goto_workspace` se añaden como las de `goto_tab`, con la fila de Linux explícita, `ctrl+alt+N` (decisión 2 de la spec).
  - El `assert` de `defaults` y el test que ya recorre la tabla detectan cualquier choque en las dos plataformas.

## `bamboo-config`
Nada en el código: las líneas pasan por `parse_keybind`. Cambia el test que hoy comprueba que `goto_workspace` y `next_workspace` se aceptan sin hacer nada: ahora se atan, y ese test se queda con acciones que siguen pendientes (`peek_sidebar`, `quit`).

## `bamboo-app`
`apply_action` gana tres ramas, como las de pestañas:
```rust
Action::NextWorkspace => self.activate_window(self.windows.next_index()),
Action::PreviousWorkspace => self.activate_window(self.windows.previous_index()),
Action::GotoWorkspace(n) => self.activate_window(self.windows.index_at(usize::from(n))),
```
`activate_window` ya ignora la ventana activa y un índice fuera de rango, deja la ventana actual (`leave_window`: termina el renombrado, informa de la pérdida de foco) y muestra la nueva (`enter_window`). No depende de si la barra lateral está desplegada, replegada o fuera de la vista (R6).

Hay que comprobar que `apply_action` no filtra estas acciones antes, por ejemplo mientras se edita el nombre de una ventana: hoy, con un nombre en edición, las teclas van al campo (H8.5), así que el atajo no llega. Es el mismo comportamiento que `goto_tab` y no se cambia.

## Alternativas descartadas
- **Generalizar `GotoTab` y `GotoWorkspace` en una sola acción con un destino** (`Goto { target, n }`): ahorra dos ramas, pero cambia el nombre interno de una acción que ya se usa en listados y tests, y la configuración sigue teniendo dos nombres distintos.
- **Usar `ctrl+shift+alt+1…9` en Linux** (la sustitución con `alt`): cuatro teclas para ir a una ventana, y en algunos escritorios `ctrl+alt+shift+número` ya mueve ventanas entre escritorios.
