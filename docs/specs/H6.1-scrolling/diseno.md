# Diseño H6.1

Enlaces: [spec](spec.md), [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md), [H3.4](../H3.4-app-keys-mouse/diseno.md).

## Dónde se engancha
```
bamboo-term   History { rows: VecDeque<Box<[Cell]>>, cap }          el almacén (R1 a R5)
            Terminal { history, display_offset }                    la vista (R6 a R11)
              ├─ scroll_region_up(top, n)  ──►  history.push(fila) si es la pantalla principal y la región entera
              ├─ view_cell(row, col)       ──►  historial + pantalla, según display_offset
              └─ scroll_up / scroll_down / scroll_to_top / scroll_to_bottom
bamboo-input  ScrollAction { Up(usize), Down(usize), Top, Bottom }    (R14)
bamboo-app    pointer.rs: rueda → ScrollAction en la principal sin reporte (R12)
            app.rs: teclas → ScrollAction o bytes al shell (R9, R13)
bamboo-render grid.rs: lee la vista con view_cell; sin cursor con offset > 0 (R15)
bamboo-config scrollback-lines → Settings.scrollback_lines → Terminal::set_scrollback_lines (R3)
```

## `bamboo-term`
- **El almacén.** `History` es un `VecDeque<Box<[Cell]>>` con un tope. `push(row: &[Cell])` copia la fila sin las celdas finales iguales a `Cell::BLANK` (con su estilo, que es un índice de la tabla de estilos, así que no hay que copiar estilos) y descarta la más antigua si pasa el tope. Una celda en blanco con color de fondo (índice de estilo distinto de 0) no es `Cell::BLANK` y se conserva, para que una fila pintada de color siga viéndose igual.
- **Cuándo se guarda.** `scroll_region_up` es el único camino por el que las filas salen por arriba. Antes de mover, si no es la pantalla alternativa y `top == 0 && bottom == rows − 1`, copia las `count` filas de arriba (hasta `rows`) al historial. `Terminal::resize` hace lo mismo con las filas que quita por arriba (R5). Con `cap == 0` no se hace nada.
- **La vista.** `display_offset: usize` en `Terminal`. `view_cell(row, col)` devuelve `grid.cell(row − …)` o una celda del historial: con `k = display_offset` y `h = history.len()`, la fila `i = h − k + row` de la vista es del historial si `i < h` y de la pantalla si no; una celda de una fila guardada con `col >= len` es `Cell::BLANK`. Con `display_offset == 0` es `grid.cell`, sin coste añadido.
- **Seguir o quedarse.** `scroll_region_up` guarda `pushed` filas; si `display_offset > 0` suma `pushed` y recorta a `history.len()`. Todo cambio del desplazamiento daña la pantalla entera (`damage_all`). Entrar en la pantalla alternativa pone `display_offset = 0`.
- **Acciones.** `scroll_up(n)`, `scroll_down(n)`, `scroll_to_top()` y `scroll_to_bottom()` cambian `display_offset` con saturación y devuelven si cambió, para que la aplicación pida un frame solo entonces. En la pantalla alternativa no hacen nada y devuelven `false`.
- **El tope.** `set_scrollback_lines(n)` cambia el tope y descarta las filas más antiguas que sobran, ajustando `display_offset`.

## `bamboo-input` y `bamboo-app`
- `ScrollAction` vive en `bamboo-input` (sin winit). `scroll_key(key, mods, alternate) -> Option<ScrollAction>` reconoce los cuatro atajos de R13 y devuelve `None` en la pantalla alternativa, de modo que la tecla sigue su camino hacia `encode`.
- `handle_key`: primero `scroll_key`; si da una acción, se aplica y no se envía nada. Si no, se codifica la tecla y, si produce bytes, se llama a `scroll_to_bottom` antes de escribirlos (R9).
- `mouse_wheel`: tras el acumulador, si `alternate == false` y `mouse_level == None`, mueve la vista en vez de llamar a `wheel_bytes`. Una muesca (`LineDelta`) se multiplica por 3 solo en este camino, para no cambiar las flechas de la pantalla alternativa.
- Cada acción que cambia el desplazamiento pide un frame (`request_redraw`).

## `bamboo-render`
- `grid.rs` sustituye `terminal.grid().cell(row, col)` por `terminal.view_cell(row, col)` en las cuatro lecturas de celdas (la fila, el cursor, el inicio y el final de un par ancho). Con desplazamiento 0 el resultado es el mismo.
- El cursor no se dibuja con `display_offset > 0`. El resto de la tubería (daño, instancias, atlas) no cambia: la vista es otra fuente de celdas.

## Alternativas descartadas
- **Un `Grid` de altura `filas + tope` con un anillo:** reserva `tope × columnas × 8` bytes desde el principio, que es lo que el presupuesto de memoria prohíbe.
- **Desplazar en el shader con un offset en píxeles:** el scroll suave por píxeles necesita dibujar una fila más y mover el origen del grid; se deja para más adelante (decisión 4).
- **Guardar las filas sin recortar:** simple, pero llena el historial de celdas vacías; el recorte es de pocas líneas.
- **Que la salida nueva devuelva siempre la vista al final:** impide leer mientras algo imprime (decisión 3).
