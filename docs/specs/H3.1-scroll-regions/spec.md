# Spec H3.1 — Regiones de scroll y modos

Historia: [incremento-03-pantalla-completa.md](../../historias/incremento-03-pantalla-completa.md#h31-regiones-de-scroll-y-modos)

**Estado: Verificada**

## Alcance
`Terminal` entiende la región de scroll (DECSTBM) y los modos DECAWM y DECOM, de modo que `less`, `vim` y las aplicaciones que dividen la pantalla (cabecera y pie fijos, cuerpo que se desplaza) se dibujan bien. Guardar y restaurar el cursor (`ESC 7`/`ESC 8`) guarda también el estilo, y el borrado selectivo (DECSCA, DECSED, DECSEL) respeta las celdas protegidas.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Pantalla alternativa (`?1049`, `?1047`, `?47`) | H3.2 |
| Respuestas del terminal (DSR, DA1, DA2, XTVERSION, OSC 10/11) | H3.3 |
| DECCKM, teclado numérico de aplicación, ratón y foco | H3.4 |
| Márgenes izquierdo y derecho (DECSLRM, `?69`) | Más adelante |
| Juegos de caracteres (`ESC ( 0`, gráficos de líneas de DEC): si `htop` o `mc` dibujan letras en lugar de líneas se añade a H3.4 | H3.4, si hace falta |
| Modo de inserción (IRM, `CSI 4 h`) y modo de nueva línea (LNM) | Más adelante |
| Tabuladores configurables (`HTS`, `TBC`, `CHT`, `CBT`) | Más adelante |
| Guardar la forma del cursor (DECSCUSR) con `ESC 7` | No se hace (decisión 1) |
| Historial (*scrollback*) de la región | Incremento 6 |

## Requisitos
**Región de scroll**
- **R1** `Terminal` guarda una región de scroll con una fila superior y una inferior (ambas incluidas). Por defecto es toda la pantalla.
- **R2** `CSI t ; b r` (DECSTBM) fija la región: `t` es la fila superior y `b` la inferior, contadas desde 1; un parámetro omitido o `0` vale `1` para `t` y el número de filas para `b`; `b` mayor que el número de filas se recorta. Si tras eso no hay al menos dos filas (`t` ≥ `b`), la secuencia se ignora sin cambiar nada. Si es válida, el cursor va al origen (R9) y la espera de ajuste de línea se anula. Una secuencia con intermedios (`CSI ? r`, `CSI SP r`) se ignora.
- **R3** La región vuelve a ser toda la pantalla al redimensionar y con `ESC c`.
- **R4** Avance de línea (`LF`, `VT`, `FF`, `ESC D`, `ESC E`) y ajuste de línea al escribir: con el cursor en la fila inferior de la región, la región se desplaza una línea hacia arriba y el cursor no se mueve; con el cursor en la última fila de la pantalla pero fuera de la región, por debajo, no pasa nada; en cualquier otro caso el cursor baja una fila. Índice inverso (`ESC M`): simétrico, con la fila superior de la región.
- **R5** `CSI n L` (IL) y `CSI n M` (DL) actúan solo si el cursor está dentro de la región: desplazan las filas desde la del cursor hasta la inferior de la región, rellenan con celdas en blanco (con el fondo del lápiz) y llevan el cursor a la columna 0. Fuera de la región no hacen nada. `n` se recorta a las filas que quedan.
- **R6** `CSI n S` (SU) y `CSI n T` (SD) desplazan la región `n` líneas hacia arriba y hacia abajo sin mover el cursor; `n` se recorta a la altura de la región. `CSI T` con más de un parámetro (el seguimiento de ratón de xterm) se ignora.
- **R7** `CSI n A` (CUU) y `CSI n F` (CPL) no cruzan la fila superior de la región si el cursor está en ella o por debajo; `CSI n B` (CUD) y `CSI n E` (CNL) no cruzan la inferior si el cursor está en ella o por encima. Fuera de esos casos, solo el borde de la pantalla.

**Modos**
- **R8** DECAWM (`CSI ? 7 h` / `l`), activado por defecto: con él desactivado, escribir en la última columna sustituye el carácter de esa columna y el cursor se queda ahí, sin ajustar de línea. Desactivarlo anula una espera de ajuste pendiente. `ESC c` lo activa.
- **R9** DECOM (`CSI ? 6 h` / `l`), desactivado por defecto: con él activado, las filas de `CUP`, `HVP` y `VPA` se cuentan desde la fila superior de la región y se recortan a ella; las columnas no cambian. Activarlo y desactivarlo lleva el cursor al origen: la fila superior de la región, columna 0, con DECOM activado y la fila 0 con él desactivado. `ESC c` lo desactiva. El origen de R2 es el mismo.
- **R10** `ESC 7` (DECSC) y `CSI s` guardan, y `ESC 8` (DECRC) y `CSI u` restauran: la posición del cursor, el estilo del lápiz (SGR), la espera de ajuste de línea y DECOM. Restaurar sin haber guardado antes lleva el cursor al origen con el lápiz por defecto, sin espera de ajuste y con DECOM desactivado. La forma y el parpadeo del cursor no se guardan. `ESC c` borra lo guardado.

**Borrado selectivo**
- **R11** `CSI Ps " q` (DECSCA): `1` protege los caracteres que se escriban a partir de ese momento; `0`, `2` y el parámetro omitido dejan de protegerlos. Un valor mayor que 2 se ignora. La protección es un bit de la celda (`Cell::flags`): la celda sigue ocupando 8 bytes. `ESC c` la desactiva.
- **R12** `CSI ? Ps J` (DECSED) y `CSI ? Ps K` (DECSEL) borran como `ED` (modos 0, 1 y 2) y `EL` (modos 0, 1 y 2), pero conservan las celdas protegidas. `ED`, `EL`, `ECH`, `ICH`, `DCH`, `IL` y `DL` siguen borrando también las protegidas. Las celdas en blanco que dejan un desplazamiento o un borrado no están protegidas, y desplazar una fila conserva la protección de sus celdas.

**Rendimiento**
- **R13** Desplazar una región daña solo las filas de la región (más las del cursor que cambian); `IL` y `DL`, desde la fila del cursor hasta la inferior de la región. Con la región por defecto el resultado es el de antes de esta historia.
- **R14** La historia no añade memoria por celda ni por línea: la celda sigue en 8 bytes y el estado nuevo son unos pocos campos de `Terminal`.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Región de scroll: DECSTBM | R1–R3 | Tests de `bamboo-term`: valores por defecto, parámetros omitidos o `0`, recorte, región de una fila ignorada, cursor al origen, intermedios ignorados, y reinicio con redimensionar y `ESC c` | Pasa (tests de `bamboo-term`) |
| El scroll, `IL` y `DL` actúan solo en la región | R4–R6 | Tests de `bamboo-term` con una región en medio: las filas fuera no cambian, el cursor en la fila inferior desplaza, fuera de la región no, `IL`/`DL` dentro y fuera, cursor a la columna 0, `SU`/`SD` sin mover el cursor, y la espera de ajuste | Pasa (tests de `bamboo-term`) |
| Los movimientos respetan los márgenes | R7 | Tests de `bamboo-term` de `CUU`, `CUD`, `CNL` y `CPL` dentro y fuera de la región | Pasa (tests de `bamboo-term`; fallan si se quita el margen superior) |
| DECAWM | R8 | Tests de `bamboo-term`: con él desactivado el texto largo se queda en la última columna; activarlo restaura el ajuste; `ESC c` | Pasa (tests de `bamboo-term`) |
| DECOM | R9 | Tests de `bamboo-term`: `CUP`, `HVP` y `VPA` relativos y recortados a la región, el origen al activar y desactivar, y `ESC c` | Pasa (tests de `bamboo-term`) |
| Guardar y restaurar el cursor | R10 | Tests de `bamboo-term`: posición, estilo, espera de ajuste y DECOM; restaurar sin guardar; `ESC 7`/`ESC 8` y `CSI s`/`CSI u` comparten estado; la forma del cursor no se guarda | Pasa (tests de `bamboo-term`, incluida la forma del cursor sin guardar) |
| Borrado selectivo | R11, R12 | Tests de `bamboo-term`: DECSCA, DECSED y DECSEL conservan lo protegido y borran el resto, `ED`/`EL` lo borran todo, el desplazamiento conserva la protección, y `size_of::<Cell>()` sigue siendo 8 | Pasa (tests de `bamboo-term`; `Cell` sigue en 8 bytes) |
| Solo se redibuja lo que cambia | R13 | Tests de `bamboo-term` sobre `damaged_rows` tras desplazar una región, `IL` y `DL` | Pasa (tests de `bamboo-term` sobre `damaged_rows`) |
| Sin cambios con la región por defecto | R4, R5, R13 | Los tests de `bamboo-term` anteriores a esta historia siguen pasando; los que cambian por R5 (la columna del cursor tras `IL`/`DL`) se actualizan a propósito | Pasa (los 87 tests anteriores pasan sin cambios: ninguno dependía de la columna del cursor tras `IL`/`DL`) |
| Se ve en la ventana real | R2, R4–R9 | `scripts/regions.sh` en Bamboo: cabecera y pie fijos con el cuerpo desplazándose, DECOM, DECAWM y el cursor guardado, con la salida esperada indicada en cada paso | Pasa (comprobado por el usuario en la ventana real) |
| Memoria | R14 | El test de `dhat` de la tabla de estilos sigue pasando y el `footprint` en reposo no cambia respecto a `main` | Pasa (`release`, 30 s: 75 MB y +0,10 s de CPU, igual que antes de la historia; el test de `dhat` sigue pasando) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones tomadas
Aprobadas por el usuario junto con la spec.

1. **`ESC 7` no guarda la forma del cursor (R10).** En H2.2 y en la historia figuraba como pendiente guardarla. xterm y la mayoría de los terminales no la guardan: DECSCUSR es un estado del terminal, no del cursor guardado. Se propone no guardarla y corregir la historia y la spec de H2.2.
2. **`IL` y `DL` llevan el cursor a la columna 0 (R5).** Es lo que hace xterm y lo que esperan `vim` y `ncurses`; hoy el cursor no se mueve. Cambia un comportamiento existente y sus tests.
3. **La protección vive en `Cell::flags` (R11).** El campo existe y está sin usar, así que la celda sigue en 8 bytes; la alternativa, una tabla aparte, costaría memoria por línea.
4. **Una región inválida se ignora por completo (R2)**, también el movimiento del cursor, como xterm.
5. **Los juegos de caracteres quedan fuera (alcance).** Es el riesgo conocido para la demo del incremento: si `htop` o `mc` dibujan letras en lugar de líneas, se añade a H3.4 sin rehacer nada de esto.
