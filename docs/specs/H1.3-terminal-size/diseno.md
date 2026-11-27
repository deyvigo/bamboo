# Diseño H1.3

## Flujo
```
Resized / ScaleFactorChanged
  → renderer.resize(superficie)                       (ya existía)
  → grid_dimensions(tamaño, celda, margen) = (filas, cols)
  → si (filas, cols) no cambió: nada más
  → Terminal::resize     (bloqueando el terminal compartido)
  → Renderer::resize_grid
  → Pty::resize          → TIOCSWINSZ → el kernel envía SIGWINCH a la shell
  → request_redraw
```
Todo ocurre en el hilo principal, así que el redibujado nunca ve un `Terminal` y un renderer con tamaños distintos (`GridRenderer::prepare` lo comprueba con un `debug_assert`).

## Orden: terminal, renderer, PTY
El PTY va el último a propósito: hasta que la shell no recibe `SIGWINCH` sigue escribiendo para el tamaño viejo. Si el `Terminal` ya tiene el tamaño nuevo, esa última salida se interpreta con las reglas nuevas (se recorta o se envuelve) en vez de quedar fuera de rango. Es lo habitual en otros emuladores.

## `Terminal::resize`
- **Filas**: `descartar_arriba = max(0, fila_cursor + 1 − filas_nuevas)`. Es el mínimo que mantiene el cursor dentro; se conservan las filas desde ahí hacia abajo, y las que sobran por abajo se descartan. Al ampliar, las filas nuevas quedan vacías abajo (no hay historial del que traerlas hasta el incremento 6).
- **Columnas**: se copia `min(columnas_viejas, columnas_nuevas)` celdas de cada fila.
- **Cursor**: `fila −= descartar_arriba`, columna acotada a `columnas_nuevas − 1`. Si el número de columnas cambió y había un ajuste diferido (`pending_wrap`), el cursor pasa a la columna siguiente a la última escrita y el ajuste se cancela: dejarlo sobre la última columna haría que el siguiente carácter sobrescribiera el anterior al ensanchar. Si se estrecha, la columna se acota después. El cursor guardado (`ESC 7`) se corrige igual.
- **Daño**: `damaged` se recrea con la nueva altura y todo marcado.
- `Grid::resize` reasigna el `Vec<Cell>` (no hay redimensionado in situ, el coste es irrelevante frente a un evento de ventana).

## Sin *reflow*
Al estrechar la ventana, las líneas largas se recortan en lugar de reajustarse. zsh redibuja el prompt al recibir `SIGWINCH`, así que el caso habitual queda bien; el contenido antiguo recortado no se recupera al volver a ensanchar. El *reflow* exige distinguir líneas lógicas de líneas visuales, y eso llega con el historial (incremento 6).

## `grid_dimensions`
Función pura en `bamboo-render::layout`, junto a `grid_pixel_size`. Usa aritmética saturada para que una ventana menor que el margen no desborde, y el mínimo de 1 evita rejillas vacías (el `Terminal` y el renderer exigen tamaño no nulo).

## `min_window_size`
Es `grid_pixel_size` con el tamaño mínimo (10 filas × 40 columnas). Vive en `bamboo-render::layout` con el resto de las cuentas de píxeles.

## Renderer
`GridRenderer::resize_grid` actualiza `settings.rows/cols`, recrea el buffer de instancias (`filas × columnas × 16` bytes; unos 235 KB para una pantalla 4K), redimensiona el buffer de fila y marca `force_all`. El atlas, el pipeline y el uniform no cambian: el origen y la celda siguen igual.

## PTY
`Pty::resize` llama a `tcsetwinsize` sobre el maestro. A diferencia del tamaño inicial de H1.1 (que debe fijarse a través del esclavo), aquí el esclavo ya está abierto por la shell, así que el maestro sirve. `ws_xpixel` y `ws_ypixel` quedan a 0.

## Tamaño mínimo de ventana
`set_min_inner_size` con el tamaño de 40×10 celdas más el margen, recalculado al cambiar el factor de escala. Evita rejillas de 1–2 columnas que rompen prompts y programas.

## Cambio de factor de escala
H1.2 reajustaba la ventana al tamaño de la rejilla al cambiar el factor. Ya no hace falta: se mantiene el tamaño de la ventana y la rejilla se recalcula con la celda nueva. Solo al arrancar la ventana se ajusta a 80×24.

## Memoria
El *drawable* de la superficie crece con la ventana (unos 4,6 MB con la ventana por defecto; maximizada en Retina son unos 58 MB de `IOSurface`, con un *footprint* total de 82 MB y un pico de 171 MB mientras se arrastra el borde, porque cada cambio de tamaño reasigna los *drawables*). El objetivo de 35 MB del incremento 1 es para la ventana por defecto; el valor maximizada se anota aparte. Con `desired_maximum_frame_latency = 1` la cadena ya usa el mínimo de dos *drawables*, así que no se puede bajar más sin cambiar de estrategia (por ejemplo, una superficie de menor resolución).

## Alternativas descartadas
- **Retrasar el redimensionado (*debounce*)**: añade un temporizador y latencia visible; recalcular es barato y solo se actúa al cruzar un múltiplo de celda.
- **Redimensionar el PTY antes que el terminal**: deja una ventana en la que la salida nueva podría escribir fuera de rango o con el ancho viejo.
- **Reflow ya**: ver arriba; sin historial sería a medias.
