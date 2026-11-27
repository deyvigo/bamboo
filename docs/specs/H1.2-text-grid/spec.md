# Spec H1.2 — Texto en una rejilla

Historia: [incremento-01-shell.md](../../historias/incremento-01-shell.md#h12-texto-en-una-rejilla)

## Alcance
La salida de la shell se interpreta (parser VT mínimo), se guarda en una rejilla de celdas de 8 bytes y se dibuja en la ventana con una fuente monoespaciada del sistema, glifos rasterizados en un atlas y un cursor de bloque. Es el primer incremento en el que se **ve** la sesión.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Colores y atributos (SGR se consume y se ignora; todo se dibuja monocromo) | Incremento 2 |
| Pantalla alternativa, regiones de scroll, modos de aplicación | Incremento 3 |
| Fuente y colores desde el `.conf` | Incremento 4 |
| Fuentes de fallback, shaping, ligaduras, caracteres anchos (`unicode-width`), combinantes | Incremento 5 |
| Historial (scrollback), selección | Incremento 6 |
| Redimensionar la rejilla y el PTY con la ventana (`TIOCSWINSZ`) | H1.3 |
| Respuestas a consultas del terminal (`CSI 6n`, DA1…) | Incremento 10 |

La rejilla es de **80×24** fija. Un carácter ocupa siempre una celda.

## Requisitos
**Rejilla (`bamboo-term`)**
- **R1** `Cell` ocupa 8 bytes: `char` (4 B) + índice de estilo `u16` + flags `u16`. En este incremento el estilo es siempre `0` y no hay flags en uso.
- **R2** `Grid` guarda `filas × columnas` celdas contiguas. La celda vacía es un espacio.
- **R3** `Terminal` implementa `vte::Perform` y soporta:
  - texto imprimible con ajuste de línea diferido (el cursor no salta de línea hasta escribir el siguiente carácter);
  - C0: `BS`, `HT` (cada 8 columnas), `LF`/`VT`/`FF`, `CR`; `BEL` se ignora;
  - CSI: `A B C D E F G H f d` (movimiento), `J` (0, 1, 2, 3) y `K` (0, 1, 2) (borrado), `@ P X` (insertar, borrar y limpiar caracteres), `L M` (insertar y borrar líneas), `s u` (guardar y restaurar cursor), `?25h/l` (mostrar y ocultar cursor);
  - ESC: `7`, `8`, `D`, `E`, `M`, `c`;
  - `LF` en la última fila desplaza el contenido una fila hacia arriba (sin historial).
- **R4** Todo lo demás (SGR, OSC, DCS, otros modos privados, secuencias desconocidas) se consume y se ignora sin alterar el estado.
- **R5** `Terminal` lleva el *damage* por fila. Mover el cursor marca dañadas la fila de origen y la de destino. `damaged_rows` lista las filas dañadas y `clear_damage` las limpia.

**Fuente y glifos (`bamboo-font`, `bamboo-render`)**
- **R6** `bamboo-font` carga una fuente monoespaciada del sistema (Menlo, o Monaco o Courier si falta) mapeada en memoria con `mmap`, y calcula la celda en píxeles enteros para un tamaño en puntos y un factor de escala.
- **R7** Cada glifo se rasteriza como un mapa de bits de 8 bits **del tamaño de una celda**, con la línea base alineada y recortado a la celda. Un carácter que la fuente no tiene se dibuja como el glifo `.notdef` de la fuente.
- **R8** El atlas es una textura R8 de 512×512 con ranuras del tamaño de una celda. La ranura 0 está en blanco. Los glifos se rasterizan bajo demanda y se cachean por `char`. Si el atlas se llena, se vacía y se vuelven a pedir los glifos visibles. No se guarda copia del atlas en la RAM de la CPU.
- **R9** Se dibuja con un único `draw` instanciado: una instancia por celda con columna, fila, ranura del glifo y colores de primer plano y fondo. El *shader* mezcla fondo y primer plano según la cobertura del glifo.
- **R10** El buffer de instancias es persistente; solo se reescriben las filas con *damage*.

**Cursor, colores y disposición**
- **R11** El cursor es un bloque: la celda bajo el cursor se dibuja con primer plano y fondo intercambiados. Se oculta con `?25l`.
- **R12** Colores por defecto fijos: fondo `#1a1b26`, primer plano y cursor `#c0caf5`.
- **R13** Margen de 8 puntos en horizontal y 6 en vertical, multiplicados por el factor de escala. La ventana arranca con el tamaño exacto de la rejilla más el margen. Redimensionar la ventana no cambia la rejilla.
- **R14** Al cambiar el factor de escala se recalculan la celda y el atlas, y se redibuja todo.

**Aplicación**
- **R15** El hilo lector del PTY alimenta un `vte::Parser` que escribe en un `Terminal` compartido (`Arc<Mutex<_>>`) y avisa al bucle de eventos con un máximo de un aviso pendiente (se agrupan las ráfagas de salida). El hilo principal bloquea el `Terminal` solo mientras prepara las instancias.
- **R16** Se retira `BAMBOO_DUMP_PTY`.
- **R17** RSS con una sesión y la rejilla dibujada: ≤ 35 MB (objetivo del incremento 1).

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Rasterizado básico de glifos con atlas, sin ligaduras | R6–R10 | Tests de `bamboo-font` (métricas positivas, `A` rasteriza con tinta, todos los mapas miden una celda, línea base) y del atlas (ranuras únicas, vaciado al llenarse), y tests que dibujan en una textura fuera de pantalla y comprueban los píxeles. Manual: `ls`, `echo hola` y `->` se ven como texto, y `->` no se liga | Pasa (tests de `bamboo-font`, del atlas y de dibujado fuera de pantalla; el usuario lo confirmó en la ventana real) |
| Cursor de bloque visible en la posición correcta | R5, R11 | Tests de `bamboo-term` con secuencias típicas de zsh (posición tras el prompt, `BS`, `CSI D/C`, `CSI K`). Manual: el bloque sigue al teclear, borrar y mover con las flechas | Pasa (tests de `bamboo-term` y de píxeles; el usuario lo confirmó en la ventana real) |
| El grid usa `Cell` de 8 bytes | R1 | Test `size_of::<Cell>() == 8` | Pasa (test `cell_is_8_bytes`) |
| El parser mantiene el estado ante secuencias no soportadas | R3, R4 | Tests con SGR, OSC y secuencias desconocidas intercaladas con texto | Pasa (tests de `bamboo-term`) |
| Ajuste de línea y desplazamiento | R3 | Tests: 81 caracteres envuelven; `LF` en la última fila desplaza | Pasa (tests de `bamboo-term`) |
| Se redibuja solo lo necesario | R5, R10, R15 | Test de *damage* en `bamboo-term`; manual: CPU ≈ 0 % en reposo | Pasa (tests de *damage* y de actualización parcial idéntica a un redibujado completo; CPU 0,0 % en reposo tras una ráfaga de 3000 líneas) |
| Escala | R13, R14 | Manual: ventana ajustada a la rejilla a factor 2.0; con otro factor de escala si se dispone de él | Pasa (ventana ajustada a la rejilla a factor 2.0; probado con un cambio real de factor entre el portátil y el monitor externo en modo sin HiDPI (`2.0 ↔ 1.0`, varias veces): el atlas se reconstruye con ranuras de la celda nueva) |
| Control de memoria | R17 | `footprint` con la sesión en reposo, registrado en [memoria.md](../../memoria.md) | Pasa (provisional): 26–31 MB de *footprint* tras una ráfaga de 3000 líneas con la ventana de 1392×816; la cifra definitiva se registra al cerrar H1.4 |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (100 tests en local y CI en verde) |
