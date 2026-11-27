# Diseño H8.5

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/diseno.md) (la barra), [H8.4](../H8.4-tab-titles/diseno.md) (los títulos).

## Dónde se engancha
```
bamboo-ui      edit.rs: LineEdit { text, cursor (byte), all_selected }, EditKey     R1
             Tabs::move_tab(from, to)                                             R8
bamboo-input   Action::RenameTab, "rename_tab", cmd+shift+r                         R2
bamboo-render  set_tab_bar(labels, active, edit: Option<TabEdit>)                   R3
             bar_layout: edit_view(text, cursor, room) para la pestaña editada
bamboo-app     Session.name: Option<String>; label() = name o title                 R6
             Gui.renaming: Option<Renaming { id, edit }>                          R4, R5
             handle_key → rename_key si renaming; Ime::Commit al campo            R5
             tab_bar_click: doble clic (last_bar_click), arrastre (bar_drag)      R4, R7
```

## `bamboo-ui`
- **`LineEdit`** guarda el texto, el cursor como índice de byte en un límite de carácter y `all_selected`. `key(EditKey) -> EditOutcome { Editing, Commit(String), Cancel }`. Las palabras son lo que separa `char::is_whitespace` o la puntuación, como en los campos de macOS. `cursor_chars()` da el cursor en caracteres para el renderer.
- **`EditKey`**: `Text(&str)`, `Backspace`, `Delete`, `Left`, `Right`, `Home`, `End`, `Enter`, `Escape`, `SelectAll`, con un `EditMods { word, line }` para las flechas y `backspace`. La aplicación traduce las teclas de winit; el editor no sabe de winit.
- **`Tabs::move_tab`**: `remove` + `insert` del `Vec`, y el índice activo se recalcula para seguir a la misma pestaña.

## `bamboo-render`
- `TabEdit { index, cursor: usize (caracteres), selected: bool }`. `set_tab_bar` compara también la edición para no reconstruir la barra sin cambios.
- **`edit_view(text, cursor, room)`** (pura, con tests): los caracteres visibles (con su ancho), el primero y la celda del cursor. Si todo cabe con el cursor al final, desde el principio; si no, desde el primer carácter que deja el cursor dentro. El cursor al final ocupa una celda.
- En `bar_layout`, la pestaña editada no usa `fit_cells`: pinta su fondo de activa, el texto en color de texto, y en la celda del cursor el fondo `text` y el carácter (si hay) en `inverse`, un color nuevo de `BarColors` (el fondo del terminal, opaco). Con todo seleccionado, el fondo de las celdas de texto es `dim` y el texto `inverse`.

## `bamboo-app`
- **Etiquetas**: `refresh_tab_bar` toma `session.name` o `session.title`; la pestaña editada pone el texto del editor y su `TabEdit`.
- **Teclas**: `handle_key` mira primero `renaming`; `edit_key(event, mods)` traduce a `EditKey`. `cmd+v` lee el portapapeles y lo inserta (el editor corta en el primer salto). El resto de combinaciones con `cmd` o `ctrl` no hacen nada. `Ime::Commit` va al campo.
- **Ratón**: `bar_press` ya separa la barra; `tab_bar_click` recuerda `(Instant, índice)` de la última pulsación para el doble clic, y `bar_drag: Option<usize>` mientras el botón sigue pulsado. `cursor_moved` con `bar_drag` hace `TabStrip::hit` y, sobre otra pestaña, `move_tab`, rehace los títulos y la barra. Cualquier pulsación (en la barra fuera de la pestaña editada, o en el terminal) llama antes a `commit_rename()`.
- **Cierre**: `remove_tab` descarta `renaming` si era de esa sesión.

## Alternativas descartadas
- **Diálogo del sistema** (`NSAlert` con campo de texto): decisión 1, el usuario prefirió editar en la barra.
- **Dibujar la pestaña arrastrada flotando bajo el puntero**: decisión 3.
- **Reutilizar `Selector` o el cursor del terminal para el campo**: son de la rejilla y de su `Terminal`; el campo es otra cosa y cabe en la barra.
