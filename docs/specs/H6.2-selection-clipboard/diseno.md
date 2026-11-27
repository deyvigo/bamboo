# Diseño H6.2

Enlaces: [spec](spec.md), [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md), [H6.1](../H6.1-scrolling/diseno.md), [H5.2](../H5.2-ligature-break/diseno.md).

## Dónde se engancha
```
bamboo-term   Selection { anchor, extent: Point(line_abs, col), kind }       el modelo (R1 a R5)
            History.discarded: u64                                         líneas absolutas (R2)
            Terminal { selection }
              ├─ select_start / select_update / select_clear               las órdenes del ratón
              ├─ selection_text() -> Option<String>                        (R6)
              ├─ selection_rows() -> rangos por fila de la vista           para el renderer (R17)
              └─ InputModes.bracketed_paste                                (R13)
bamboo-input  paste_bytes(text, bracketed) -> Vec<u8>                        (R14)
bamboo-app    pointer.rs: clics, arrastre y el contador de clics múltiples   (R7 a R10)
            clipboard.rs: trait Clipboard + ArboardClipboard               (R11, R12)
            app.rs: cmd+c, cmd+v, el aviso y NSAlert                       (R11, R15, R16)
bamboo-render grid.rs: fondo de selección y rotura de ligaduras              (R17, R18)
bamboo-config selection-background, paste-warn-lines                         (R16, R17)
```

## `bamboo-term`
- **Líneas absolutas.** `History` cuenta `discarded` (filas descartadas por el tope o por `CSI 3 J`). La línea absoluta de una fila es `discarded + índice`, con el índice en el historial seguido de la pantalla. Una fila que sale por arriba conserva su número; solo cambia el índice. Con la pantalla alternativa, las líneas son las de la pantalla (no hay historial, R3 borra la selección al entrar y salir).
- **Puntos.** `Point { line: u64, col: usize }`. Las órdenes del ratón llegan en celdas de la vista; `Terminal` las convierte con `display_offset` y el tamaño del historial.
- **Expansión.** `Word` y `Line` se resuelven al crear y al mover el extremo, no al pintar: `Selection` guarda los puntos ya expandidos y el ancla original para poder invertir el arrastre (como `xterm`: al arrastrar hacia atrás sobre una palabra, el ancla se queda con la palabra inicial entera).
- **Texto.** `selection_text` recorre las líneas del rango, las lee con `line_cell(line, col)` (la versión sin `display_offset` de `view_cell`), recorta los blancos del final y une con `\n`. Es el único sitio donde la selección reserva memoria.
- **Rangos para pintar.** `selection_rows()` devuelve, por cada fila de la vista, `Option<(col_ini, col_fin)>` ya recortado a la vista. Un `Vec` reutilizado por el renderer evita reservar en cada frame.

## `bamboo-input` y `bamboo-app`
- `paste_bytes` es una función pura: filtra, sustituye los saltos de línea si no hay `?2004` y envuelve con las marcas si lo hay.
- `pointer.rs` añade `Selector`, el estado del gesto: cuenta de clics, hora y celda del último, botón sujeto. Recibe eventos ya convertidos a celdas y devuelve órdenes (`Start(kind, cell)`, `Update(cell)`, `Clear`, `ScrollAndUpdate(rows, cell)`). Sin winit, probable con tiempos simulados.
- `Clipboard` es un trait con `get() -> Option<String>` y `set(&str)`. El de `arboard` se crea una vez, al arrancar; un error de creación deja un portapapeles que registra el fallo y no hace nada.
- El aviso: `paste_needs_confirmation(text, threshold, bracketed)` es una función pura; el diálogo es una función aparte que llama a `NSAlert` (`runModal`), que bloquea el bucle de eventos mientras está abierto. Con un trait `Confirm` en las pruebas.
- `handle_key`: `cmd`+`c` y `cmd`+`v` se reconocen después de `scroll_key` y antes de `encode`.

## `bamboo-render`
- `grid.rs` recibe los rangos y, al construir la instancia de cada celda, sustituye el fondo por el de selección. Es el mismo camino que el fondo de celda (H4.7): no hay estructuras nuevas.
- **Ligaduras.** `wanted_breaks` ya calcula los grupos sustituidos de una fila. Para cada fila con rango, un grupo que cubre celdas dentro y fuera del rango se añade al conjunto de roturas. Sin rango, el coste es cero.

## Alternativas descartadas
- **Anclar a celdas de pantalla y borrar la selección al desplazarse:** más simple, pero no deja seleccionar más de una pantalla ni leer mientras se selecciona.
- **Copiar con el estilo (RTF):** nada lo pide; el texto plano es lo que se pega en un terminal.
- **Un diálogo propio dibujado por el renderer:** necesita una interfaz que el incremento 9 sustituirá.
- **Guardar la selección dentro de `Grid`:** el historial y la pantalla son almacenes distintos; la selección cruza los dos.
