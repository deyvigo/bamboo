# Diseño H11.5

Enlaces: [spec](spec.md), [H1.1](../H1.1-pty-shell/spec.md) (`Ime::Commit`), [H2.2](../H2.2-cursor/diseno.md) (cursor), [H8.5](../H8.5-rename-reorder-tabs/spec.md) (campo de texto), [H11.1](../H11.1-search/spec.md) (búsqueda).

## Dónde se engancha
```
bamboo-app     composing.rs: preedit(texto, cursor en bytes) y compose(LineEdit, Preedit)       R1, R5
               app.rs: Gui.preedit; Ime::Preedit / Commit / Disabled; cancel_preedit en         R1, R3, R5
                       show_active_tab, leave_window y al perder el foco
                       place_ime: set_ime_cursor_area con la celda del cursor tras cada frame    R4
bamboo-render  grid.rs: Preedit { text, cursor }, PreeditCells; set_preedit; las celdas de la    R1, R2
                       vista se leen a través de la composición (GridRenderer::view_cell)
               grid/tab_bar.rs: TabEdit y SearchBox ganan composing: el subrayado del campo      R5
```

## Terminal
- `GridRenderer::set_preedit(Option<Preedit>)` guarda el texto y el cursor (en caracteres). En cada frame, `collect_preedit_rows` la coloca en el cursor (`PreeditCells`) y, si cambió, reconstruye la fila en la que estaba y la de ahora. Con la vista desplazada no se coloca.
- Donde hoy se lee `terminal.view_cell(row, col)` (al dar forma a la fila y al construir cada celda) se pasa por `GridRenderer::view_cell(terminal, row, col)`: en la fila del cursor de la vista y desde su columna, las celdas salen de la composición (un carácter ancho da su celda y un `SPACER`), con el estilo por defecto y `Underline::Single`; el resto, de la rejilla. Así la composición pasa por el shaping, el atlas y las ligaduras como cualquier texto.
- El cursor se dibuja en la columna del cursor más el ancho de los caracteres anteriores al cursor de la composición. Para la fila del cursor, el seguimiento de cambios del cursor (que reconstruye la fila al moverse) usa esa columna.

## Campos
- La aplicación da al campo el texto `antes + composición + después` (`compose`), con el cursor donde dice el IME, y `TabEdit` y `SearchBox` ganan `composing: Option<(primero, cuántos)>`: `field_shapes` dibuja bajo esos caracteres una línea del color del texto. El texto del `LineEdit` no cambia, y mientras se compone no se ve la selección.

## Aplicación
- `WindowEvent::Ime(Ime::Preedit(text, cursor))`: con `text` vacío, `None`; si no, `(text, cursor)` con el cursor de bytes pasado a caracteres (al final si no viene). Va al campo abierto (renombrar o búsqueda) o al terminal.
- `Ime::Commit` limpia la composición y va al campo o a la shell, como antes; `Ime::Disabled` la limpia.
- Al cambiar de pestaña o de ventana y al perder el foco, `cancel_preedit` descarta la composición del sistema (`discardMarkedText` del `NSTextInputContext` de la vista, en `appearance.rs`) y apaga y enciende el IME (`set_ime_allowed`) para que winit la olvide también.
- **Atajos durante una composición**: con texto marcado, winit pasa cada tecla a `interpretKeyEvents`; con `cmd+shift+]` el sistema confirma la tecla muerta (`´` llegaba a la shell) y winit no envía el `KeyboardInput`, así que el atajo se perdía. Al pulsar `cmd` (`ModifiersChanged`, que llega antes que la tecla) con una composición, `ime_modifiers` la descarta y apaga el IME hasta soltar `cmd`: la tecla del atajo llega como cualquier otra.
- Tras dibujar, si el cursor cambió de celda, `window.set_ime_cursor_area(posición de la celda, tamaño de la celda)` en píxeles físicos, desde el origen de la rejilla.

## Alternativas descartadas
- **Escribir la composición en la rejilla y borrarla después**: se mezcla con la salida que llega mientras tanto y con el historial.
- **Dibujarla con las formas de la barra** (como la caja de búsqueda): usaría la fuente de las barras y no la del terminal, y no se alinearía con las celdas.
