# Atajos de teclado

## Sintaxis

```
keybind = <modificadores>+<tecla>=<acción>[:argumento]
```

- **Modificadores**: `cmd` / `super`, `ctrl`, `alt` / `opt`, `shift`.
- **Teclas**: letras, dígitos, `enter`, `tab`, `backspace`, `left`, `right`, `up`, `down`, `f1`…`f12`, `plus`, `minus`, `comma`, etc.
- **Secuencias tipo leader**: `keybind = ctrl+a>c=new_tab` (pulsar `ctrl+a`, después `c`). La espera máxima es `keybind-sequence-timeout`. Mientras hay una secuencia pendiente se muestra un indicador.
- **Desactivar uno**: `keybind = cmd+w=unbind`.
- **Quitar todos los defaults**: `keybind = clear`.
- **Argumentos**: `goto_tab:3`, `send_text:\x1b[A`, `resize_sidebar:+20`, `move_sidebar:left`.

Los conflictos (dos acciones para el mismo atajo) se reportan como aviso y prevalece la última definición.

## Prioridad

1. Atajos del usuario.
2. Atajos por defecto.
3. Codificación de la tecla hacia el PTY.

Los atajos habituales de edición de texto en macOS (como `cmd+backspace`) funcionan sin configurar nada, porque forman parte de los atajos por defecto. Un atajo del usuario para la misma combinación **sobrescribe** al de por defecto; `unbind` lo desactiva.

## Atajos por defecto (macOS)

| Atajo | Acción |
|---|---|
| `cmd+t` / `cmd+w` | `new_tab` / `close_tab` |
| `cmd+shift+]` / `cmd+shift+[` | `next_tab` / `previous_tab` |
| `cmd+1` … `cmd+9` | `goto_tab:N` |
| `cmd+shift+b` | `toggle_sidebar` |
| `cmd+shift+l` | `move_sidebar:toggle` (izquierda ↔ derecha) |
| `cmd+n` | `new_workspace` |
| `cmd+alt+down` / `cmd+alt+up` | `next_workspace` / `previous_workspace` |
| `cmd+ctrl+1` … `cmd+ctrl+9` | `goto_workspace:N` |
| `cmd+shift+r` | `rename_tab` |
| `cmd+c` / `cmd+v` | `copy` / `paste` |
| `cmd+plus` / `cmd+minus` / `cmd+0` | `increase_font_size` / `decrease_font_size` / `reset_font_size` |
| `cmd+backspace` | `send_text:\x15` (borra hasta el inicio de la línea) |
| `ctrl+backspace` | `send_text:\x17` (borra la palabra anterior) |
| `alt+backspace` | `send_text:\x1b\x7f` (borra la palabra anterior en zsh) |
| `cmd+left` / `cmd+right` | `send_text:\x01` / `send_text:\x05` (inicio y fin de la línea) |
| `alt+left` / `alt+right` | `send_text:\x1bb` / `send_text:\x1bf` (palabra anterior y siguiente) |
| `shift+pageup` / `shift+pagedown` | `scroll_up` / `scroll_down` (una página: las filas de la pantalla menos una) |
| `cmd+home` / `cmd+end` | `scroll_to_top` / `scroll_to_bottom` |
| `cmd+k` | `clear_screen` |
| `cmd+f` | `search` |
| `cmd+shift+up` / `cmd+shift+down` | `jump_to_prompt:-1` / `jump_to_prompt:+1` |
| `cmd+,` | `open_config` |
| `cmd+shift+,` | `reload_config` |
| `cmd+ctrl+f` | `toggle_fullscreen` |
| `cmd+q` | `quit` |

En Linux, `cmd` se sustituye por `ctrl+shift`.

### Historial

El historial de la pantalla principal se recorre con la rueda (una muesca son 3 filas), con el trackpad (una fila por cada alto de celda recorrido) y con los atajos `scroll_*` de arriba. Mientras lees, la salida nueva no mueve lo que ves; al teclear algo que va al shell, o con `cmd+end`, la vista vuelve al final. En la pantalla alternativa (`vim`, `less`) no hay historial: la rueda envía flechas y los atajos de arriba llegan a la aplicación. Con el ratón reportado, la rueda va a la aplicación.

> **Hoy, los cuatro atajos de desplazamiento son fijos.** `keybind` llega con el incremento 7, y entonces `scroll_up`, `scroll_down`, `scroll_to_top` y `scroll_to_bottom` podrán asignarse y desactivarse como el resto.

## Acciones disponibles

| Grupo | Acciones |
|---|---|
| Pestañas | `new_tab`, `close_tab`, `next_tab`, `previous_tab`, `goto_tab:N`, `rename_tab` |
| Ventanas (barra lateral) | `new_workspace`, `close_workspace`, `rename_workspace`, `next_workspace`, `previous_workspace`, `goto_workspace:N` |
| Barra lateral | `toggle_sidebar`, `peek_sidebar`, `move_sidebar:left\|right\|toggle`, `resize_sidebar:±N` |
| Edición | `copy`, `paste`, `select_all`, `clear_screen` |
| Navegación | `scroll_up`, `scroll_down`, `scroll_to_top`, `scroll_to_bottom`, `jump_to_prompt:±1`, `search` |
| Fuente | `increase_font_size`, `decrease_font_size`, `reset_font_size` |
| Ventana | `toggle_fullscreen` |
| Aplicación | `open_config`, `reload_config`, `quit` |
| Texto | `send_text:<texto>` |
| Control | `unbind` |

`utrr +list-actions` imprime la lista vigente y `utrr +list-keybinds` los atajos activos.

## Codificación hacia el PTY

Las teclas que no coinciden con ningún atajo se codifican como bytes para el programa en ejecución:

- Modo legado para teclas de edición, cursores y funciones.
- Protocolo de teclado extendido (secuencias `CSI u`) cuando la aplicación lo solicita.
- `macos-option-as-alt` controla si `option` envía Meta (`ESC` + tecla) para atajos de zsh como `alt+b` o `alt+f`. Por defecto está en `false` y `option` compone los caracteres especiales del teclado.
