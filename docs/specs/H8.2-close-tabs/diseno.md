# Diseño H8.2

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/diseno.md), [H1.4](../H1.4-shell-exit/spec.md), [H6.2](../H6.2-selection-clipboard/spec.md) (el diálogo de pegar).

## Dónde se engancha
```
bamboo-input  Action::CloseTab, "close_tab", cmd+w                                R1
bamboo-pty    Pty::foreground_process() -> Option<ForegroundProcess { pid, name }>  R2
              tcgetpgrp(master) != pid de la shell; nombre por sistema
bamboo-app    dialog::confirm_close_tab(name: Option<&str>) -> bool                R3
            closing.rs: should_close(foreground, confirm) -> bool (sin winit)    R3
            Gui::close_tab → remove_tab(index)                                   R4
            App::window_event: sin pestañas → event_loop.exit()                  R5
```

## `bamboo-pty`
- `tcgetpgrp` sobre el maestro funciona en macOS y en Linux: da el grupo en primer plano de la sesión del esclavo. La shell es líder de sesión y de su grupo (`setsid`), así que la compara con su `pid`.
- El nombre en macOS sale de `proc_name` (libproc, en `libSystem`, sin enlazar nada más); en Linux, de `/proc/<pid>/comm` sin el salto final. Si falla, `None`: el diálogo dice «A program».
- Con la shell ya terminada (`state.has_exited()`) no se consulta nada.

## `bamboo-app`
- **`should_close`** recibe el resultado de `foreground_process` y la función que pregunta (`FnMut(Option<&str>) -> bool`), como `paste::paste` recibe la suya: se prueba sin diálogo.
- **`close_tab`** (acción): `should_close(session.pty.foreground_process(), dialog::confirm_close_tab)` y, si sí, `remove_tab(active)`.
- **`remove_tab(index)`** es la parte común con `close_session` (H8.1): quita la sesión de `Tabs`, la suelta, y si era la activa llama a `show_active_tab(None)`; si no, `refresh_tab_bar()`. Devuelve si quedan pestañas.
- **Fin de la ventana.** `apply_action` no tiene el `event_loop`; tras procesar un evento de ventana, `App::window_event` mira `gui.tabs.is_empty()` y llama a `event_loop.exit()`. `ShellExited` ya lo hace por su cuenta.
- **El `ShellExited` tardío** de la sesión cerrada no encuentra su id y no hace nada (ya era así en `close_session`).

## Alternativas descartadas
- **Recorrer el árbol de procesos** (`proc_listchildpids`, `/proc/*/stat`) para contar trabajos en segundo plano: decisión 2.
- **Una hoja (`beginSheetModal`) en vez de un diálogo modal**: necesita un bloque de Objective-C y un estado pendiente en `Gui`; el modal es lo que ya hace el pegado.
- **Cerrar sin soltar el `Pty` hasta que llegue `ShellExited`**: dejaría una sesión fantasma fuera de la barra; soltarlo ya hace lo correcto.
