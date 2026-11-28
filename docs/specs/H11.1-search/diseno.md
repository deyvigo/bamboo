# Diseño H11.1

Enlaces: [spec](spec.md), [H6.2](../H6.2-selection-clipboard/spec.md) (selección por líneas absolutas), [H6.3](../H6.3-low-memory-history/spec.md) (historial por bloques), [H6.5](../H6.5-reflow/spec.md) (reflow), [H8.5](../H8.5-rename-reorder-tabs/spec.md) (campo de texto), [H9.7](../H9.7-peek-sidebar/spec.md) (dibujar sobre el terminal), [H10.5](../H10.5-prompt-navigation/diseno.md) (recorrer líneas absolutas).

## Dónde se engancha
```
bamboo-term     terminal/search.rs: Search { pattern, current, count }, Pattern (smart case)      R4–R12
                  search(query) -> bool, search_step(older) -> bool, search_end(select)
                  search_count(), fill_search_rows(&mut Vec<Vec<(usize, usize, bool)>>)            R9, R11
                history.rs: BlockReader + row_with(index, reader): un bloque, sin la caché          R10
bamboo-config   search-background, search-current-background                                      R13
bamboo-render   grid.rs: fondo de las coincidencias por celda, como la selección                  R11
                grid/tab_bar.rs: SearchBox y search_box_shapes (campo y contador)                  R1
bamboo-app      searching.rs: SearchField (LineEdit) y las teclas; app.rs: abrir y cerrar         R1–R3, R8
```

## Buscar en `Terminal`
- El texto se recorre por **líneas lógicas**: filas unidas mientras la anterior acaba con `WRAPLINE`. De cada fila se toma su texto (sin `SPACER` ni `WRAP_PAD`) con un mapa de carácter → columna, y los blancos finales de la última fila no cuentan. Una coincidencia es `(línea absoluta de inicio, columna)` hasta `(línea, columna)` de fin.
- `Pattern` guarda lo buscado como `Vec<char>` y si distingue mayúsculas; compara carácter a carácter (con `to_lowercase` de un carácter cuando no distingue). Sin crates nuevos.
- **Contar y situar la actual** (R9): una pasada por el historial (con el `BlockReader`) y después la pantalla, uniendo filas partidas, contando cuántas hay hasta la actual y el total.
- **Ir a la anterior o a la siguiente** (R7, R8): desde la línea de la actual hacia arriba o hacia abajo, línea lógica a línea lógica, y al llegar a un extremo desde el otro. Para R10, la búsqueda y el contador leen el historial con un `BlockReader` propio (`History::row_with` descomprime un bloque en él, sustituyendo al anterior, sin tocar la caché de la vista). Los resaltados leen solo lo que se ve, por la caché de la vista.
- `fill_search_rows` da, para cada fila de la vista, los tramos de columnas resaltados y si son de la actual. Para las líneas lógicas que empiezan por encima de la vista lee hacia arriba hasta su inicio (pocas filas).
- La actual se guarda como líneas absolutas. Si deja de ser una coincidencia donde estaba (salida nueva, historial descartado), no se resalta y el siguiente paso busca desde ella. El reflow, `CSI 3 J` y el cambio de pantalla la olvidan (`forget_search_match`), como a la selección, y el siguiente paso busca desde abajo de la vista (R12).

## Pintar
- El renderer ya pide a `Terminal` los tramos seleccionados por fila (`fill_selection_rows`) y solo reconstruye las filas cuyo tramo cambió. Los resaltados siguen el mismo camino: un segundo vector por fila y, en `look`, el fondo de búsqueda gana a la selección y el texto toma el color del fondo del terminal.
- La caja se dibuja con las formas de la barra (`Shape::Rect` redondeado, `field_shapes` del campo de renombrar y un `TextRun` con el contador) encima de todo, como la barra asomada de H9.7. Mide lo que necesita el campo (unas 24 celdas de la fuente de la barra) más el contador.

## La aplicación
- `Gui` gana `search: Option<SearchField>` (la pestaña, `LineEdit`) y cada `Session` su último texto (`search_text`). Las teclas se reparten como en `rename_key`: el atajo de `search` selecciona el texto, y `enter`, `shift+enter`, `escape`, `cmd+g` y `cmd+shift+g` van antes del campo.
- Cada cambio del texto llama a `Terminal::search`; cada paso, a `search_step`; después la caja se rehace con `search_count`. `show_active_tab` y `leave_window` cierran la búsqueda antes de cambiar de terminal, y un clic en el terminal también.

## Alternativas descartadas
- **Guardar todas las coincidencias**: rápido al recorrer, pero su memoria crece con lo que se busca y cambia con cada línea de salida.
- **Buscar en otro hilo**: el historial vive tras el `Mutex` del terminal; una pasada acotada (R15) no lo justifica.
- **Un crate de búsqueda (`memchr`, `regex`)**: las celdas no son bytes contiguos; convertir cada bloque a texto costaría lo mismo que comparar directamente.
