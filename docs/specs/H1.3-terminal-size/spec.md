# Spec H1.3 — Tamaño del terminal

Historia: [incremento-01-shell.md](../../historias/incremento-01-shell.md#h13-tamaño-del-terminal)

## Alcance
La rejilla deja de ser fija: sus filas y columnas se calculan a partir del tamaño de la ventana, la celda y el margen, y se recalculan al redimensionar la ventana o al cambiar el factor de escala. El `Terminal`, el renderer y el PTY se mantienen sincronizados, y la shell se entera del nuevo tamaño (`TIOCSWINSZ`, que el kernel acompaña de `SIGWINCH`).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| *Reflow*: reajustar las líneas largas a la nueva anchura | Incremento 6 (con el historial) |
| Recuperar líneas del historial al agrandar la ventana | Incremento 6 |
| Tamaño en píxeles dentro de `winsize` (`ws_xpixel`, `ws_ypixel`) | Cuando lo necesite un protocolo gráfico |
| Pantalla alternativa y su propio redimensionado | Incremento 3 |
| Cerrar la ventana cuando termina la shell | H1.4 |

## Requisitos
- **R1** `grid_dimensions` calcula `columnas = ⌊(ancho − 2·margen_x) / ancho_celda⌋` y `filas = ⌊(alto − 2·margen_y) / alto_celda⌋`, con un mínimo de 1 en cada eje. El sobrante de píxeles queda como fondo a la derecha y abajo.
- **R2** `Terminal::resize(filas, columnas)`:
  - si hay menos filas, se descartan primero las de arriba **solo** lo necesario para que el cursor siga visible (sin historial no se pueden conservar); si el cursor está arriba, se descartan las de abajo;
  - si hay más filas, se añaden filas vacías abajo;
  - las columnas sobrantes se truncan y las nuevas se rellenan con celdas vacías, sin reflow;
  - el cursor y el cursor guardado se acotan a la nueva rejilla; si cambia el número de columnas y había un ajuste de línea diferido, se resuelve: el cursor pasa a la columna que seguía a la última escrita (acotada a la nueva anchura) y el ajuste se cancela;
  - se marca daño total.
- **R3** `Renderer::resize_grid(filas, columnas)` recrea el buffer de instancias para el nuevo tamaño y fuerza un redibujado completo.
- **R4** `Pty::resize(tamaño)` aplica `TIOCSWINSZ` al maestro; la shell recibe `SIGWINCH`.
- **R5** La aplicación:
  - al arrancar, calcula la rejilla a partir del tamaño real de la ventana (que sigue abriéndose ajustada a 80×24, como en H1.2) y crea con ella el `Terminal` y el PTY;
  - en `Resized` y `ScaleFactorChanged` recalcula la rejilla y, **solo si cambia**, actualiza por este orden el `Terminal`, el renderer y el PTY;
  - ignora los tamaños con algún eje a 0 (ventana minimizada).
- **R6** La ventana no puede reducirse por debajo de 40 columnas × 10 filas (más el margen); el mínimo se actualiza al cambiar la celda.
- **R7** Al cambiar el factor de escala ya no se reajusta la ventana a 80×24 (H1.2): se conserva su tamaño y se recalcula la rejilla.
- **R8** Redimensionar no deja de ser incremental: se redibuja solo lo necesario y el CPU en reposo sigue en ≈ 0 %.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Tras un resize, `tput cols` y `tput lines` reflejan el tamaño real | R4 | Test de integración en `bamboo-pty`: `stty size` y `tput cols`/`tput lines` antes y después de `Pty::resize`; la shell recibe `SIGWINCH`. Manual: redimensionar la ventana y ejecutar `tput cols; tput lines` | Pasa (tests de `bamboo-pty` con `stty size`, `tput` y `SIGWINCH`; confirmado por el usuario en la ventana real) |
| Columnas y filas se calculan a partir de la celda y el margen | R1, R5 | Tests de `grid_dimensions` (exactitud, sobrante, mínimo de 1, tamaño menor que el margen). Manual: una línea de `x` de `tput cols` caracteres llena exactamente el ancho útil | Pasa (tests de `grid_dimensions`; la línea de `x` llena exactamente el ancho útil en la ventana real) |
| El terminal conserva su contenido de forma coherente | R2 | Tests de `Terminal::resize` (reducir y ampliar filas y columnas, cursor siempre visible, daño total) | Pasa (tests de `Terminal::resize` y `Grid::resize`) |
| El renderer dibuja bien tras cambiar de tamaño | R3 | Test de dibujado fuera de pantalla: redimensionar y dibujar da los mismos píxeles que una rejilla nueva de ese tamaño | Pasa (tests de dibujado fuera de pantalla: crecer, encoger y seguir dibujando) |
| La aplicación solo actúa si el tamaño de la rejilla cambia | R5 | Manual: arrastrar el borde de la ventana; el log muestra `terminal resized` solo al cruzar un múltiplo de celda | Pasa (el log muestra `terminal resized` solo al cruzar un múltiplo de celda) |
| Mínimo de ventana | R6 | Manual: intentar reducir la ventana por debajo de 40×10 | Pasa (10×40, probado por el usuario) |
| Cambio de escala | R7 | Manual con una pantalla de distinto factor, si se dispone de ella (misma prueba pendiente en H0.2 y H1.2) | Pasa (probado con un cambio real de factor entre el portátil y el monitor externo en modo sin HiDPI (`2.0 ↔ 1.0`, varias veces); la ventana mantiene su tamaño y la rejilla pasa de 24×80 a 24×85 y vuelve) |
| Control de memoria | R8 | `footprint` con la ventana por defecto, registrado en [memoria.md](../../memoria.md). Se anota también el valor maximizada | Pasa: ventana por defecto 26–31 MB (CPU 0,0 %); maximizada 82–88 MB con pico de 173 MB al arrastrar, anotado en `memoria.md` como valor conocido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (121 tests en local y CI en verde) |
