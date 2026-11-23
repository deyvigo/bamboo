# Spec H3.3 — Consultas del terminal

Historia: [incremento-03-pantalla-completa.md](../../historias/incremento-03-pantalla-completa.md#h33-consultas-del-terminal)

**Estado: En curso**

## Alcance
Las aplicaciones preguntan al terminal quién es, dónde tiene el cursor, cuánto mide y de qué colores es, escribiendo una secuencia en la salida y leyendo la respuesta de la entrada. `Terminal` entiende esas consultas y deja las respuestas en una cola; la aplicación las escribe en el PTY.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Consultas de modos (DECRQM, `CSI ? Ps $ p`), de estado (DECRQSS) y de capacidades (XTGETTCAP) | Más adelante |
| Atributos del terminal terciarios (DA3, `CSI = c`) y posición ampliada (DECXCPR, `CSI ? 6 n`) | Más adelante |
| Consultar o cambiar el color del cursor (`OSC 12`) y la paleta (`OSC 4`), y cambiar el fondo y el texto (`OSC 10` y `OSC 11` con un valor) | Incremento 10 |
| Acciones de ventana (`CSI t` para redimensionar, minimizar o mover): solo se contestan las consultas | No se hace |
| Reporte de foco, ratón y teclado ampliado | H3.4 |
| El título de la ventana (`OSC 0`, `1`, `2`) | Incremento 10 |

## Requisitos
- **R1** Cada consulta soportada añade su respuesta a una cola de bytes de `Terminal`, en el orden en que llegaron. `take_replies()` la devuelve y la vacía. Una consulta no cambia el cursor, el lápiz ni la pantalla, ni daña ninguna fila.
- **R2** Atributos primarios (DA1): `CSI c` y `CSI 0 c` responden `ESC [ ? 62 ; 22 c` (un VT220 con color). Con otro parámetro no se responde.
- **R3** Atributos secundarios (DA2): `CSI > c` y `CSI > 0 c` responden `ESC [ > 1 ; 10 ; 0 c`.
- **R4** Versión (XTVERSION): `CSI > q` y `CSI > 0 q` responden `ESC P > | uTrr 0.0.1 ESC \`, con la versión del paquete.
- **R5** Estado del dispositivo (DSR): `CSI 5 n` responde `ESC [ 0 n` (todo en orden). `CSI 6 n` responde la posición del cursor, `ESC [ fila ; columna R`, desde 1; con DECOM activado la fila se cuenta desde la fila superior de la región. Otros valores no se responden.
- **R6** Tamaño (`CSI Ps t`): `CSI 18 t` responde `ESC [ 8 ; filas ; columnas t` y `CSI 19 t`, `ESC [ 9 ; filas ; columnas t` (en un terminal sin ventana separada son lo mismo). `CSI 14 t` responde `ESC [ 4 ; alto ; ancho t` con el tamaño del área de texto en píxeles y `CSI 16 t`, `ESC [ 6 ; alto ; ancho t` con el de una celda. Las dos últimas solo se responden una vez que la aplicación ha dicho el tamaño de la celda. Cualquier otro valor se ignora: nunca se mueve ni se redimensiona nada.
- **R7** Colores (`OSC 10 ; ? ST` y `OSC 11 ; ? ST`): responden el color de texto y de fondo por defecto, `OSC 10 ; rgb:rrrr/gggg/bbbb ST` y `OSC 11 ; …`, con cada canal de 8 bits repetido en dos bytes (`1a` es `1a1a`) y con el mismo terminador que la consulta (BEL o `ESC \`). Si la aplicación aún no ha dicho los colores, no se responde. `OSC 10` y `OSC 11` con un valor, y cualquier otro `OSC`, se siguen ignorando.
- **R8** Una consulta con la marca de secuencia ignorada, con intermedios no soportados o mal formada no se responde.
- **R9** La cola de respuestas está acotada: guarda como mucho 1 024 bytes y descarta las respuestas que no caben, de modo que una aplicación que pregunte sin parar sin leer no hace crecer la memoria.
- **R10** `Terminal` recibe de la aplicación los colores por defecto (`set_default_colors`) y el tamaño de la celda en píxeles (`set_cell_pixels`), al arrancar y cuando cambian (cambio de escala).
- **R11** La aplicación vacía la cola después de cada salida de la shell y la escribe en el PTY. Una consulta se responde aunque la ventana no tenga foco.
- **R12** `ESC c` no descarta las respuestas ya pendientes: se pidieron antes.
- **R13** (añadido tras `vttest`) `ESC # 8` (DECALN) rellena la pantalla de `E` con el estilo por defecto, deja la región de scroll completa, desactiva DECOM y lleva el cursor al origen. Las demás secuencias `ESC #` se ignoran. No es una consulta, pero la primera pantalla del menú 1 de `vttest` la necesita.
- **R14** (añadido tras `vttest`) `CSI ? 3 h` y `CSI ? 3 l` (DECCOLM) solo actúan si el programa activó antes `CSI ? 40 h`. Entonces cambian el número de columnas a 132 (`h`) o a 80 (`l`), limpian la pantalla, dejan la región completa, desactivan DECOM y llevan el cursor al origen. La ventana no cambia de tamaño: la cuadrícula se dibuja recortada o con espacio de sobra hasta que la ventana se redimensione, y entonces vuelve al tamaño de la ventana. La aplicación ajusta el renderer y avisa a la shell del nuevo tamaño antes de dibujar. `ESC c` desactiva `?40` y no cambia las columnas.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| DA1, DA2 y XTVERSION | R1–R4, R8 | Tests de `utrr-term`: la respuesta exacta de cada consulta, con y sin parámetro `0`, y el silencio ante parámetros distintos, intermedios no soportados y la marca de ignorada | Pasa (tests de `utrr-term`) |
| DSR y posición del cursor | R5 | Tests de `utrr-term`: `5n`, `6n` en el origen y en otra posición, con la espera de ajuste, con DECOM y una región, y valores no soportados | Pasa (tests de `utrr-term`) |
| Tamaño de ventana | R6, R10 | Tests de `utrr-term`: `18t` y `19t`, `14t` y `16t` antes y después de `set_cell_pixels`, y otros valores sin respuesta ni efecto | Pasa (tests de `utrr-term`; las acciones de ventana no se ejecutan) |
| Colores `OSC 10` y `OSC 11` | R7, R10 | Tests de `utrr-term`: la respuesta con terminador BEL y con `ESC \`, el formato de 16 bits, el silencio sin colores y que fijar un valor no se responde ni cambia nada | Pasa (tests de `utrr-term`; falla si el terminador no sigue al de la consulta) |
| Las consultas no tocan el estado | R1 | Test de `utrr-term`: el cursor, el lápiz, la pantalla y `damaged_rows` no cambian | Pasa (test de `utrr-term`) |
| La cola está acotada y ordenada | R1, R9, R12 | Tests de `utrr-term`: varias consultas seguidas responden en orden, el desbordamiento descarta sin cambiar lo ya guardado y `ESC c` conserva lo pendiente | Pasa (tests de `utrr-term`; falla sin el límite) |
| La aplicación responde al PTY | R10, R11 | `scripts/queries.sh` en uTrr: envía cada consulta y muestra la respuesta recibida, que debe coincidir con la tabla del script | Pasa (`scripts/queries.sh` en uTrr: 15 de 15 `ok`) |
| `vttest` | R2–R6 | Manual con `vttest` (instalarlo es decisión del usuario): los menús 1 (cursor), 2 (pantalla) y 6 (informes del terminal); las desviaciones se anotan en el diseño y cada una se corrige o se aplaza con su motivo | Aplazada: se retoma cuando exista el tamaño de fuente (con la fuente actual, demasiado grande, `vttest` necesita demasiado espacio) |
| DECALN | R13 | Tests de `utrr-term`: rellena de `E`, reinicia región, DECOM y cursor, daña todas las filas e ignora `ESC # 3/4/5/6` | Pasa |
| DECCOLM | R14 | Tests de `utrr-term`: ignorado sin `?40`, con `?40` cambia a 132 y a 80 columnas, limpia, reinicia región, DECOM y cursor, y `ESC c` olvida `?40` | Pasa |
| Memoria | R9 | El `footprint` en reposo no cambia respecto a `main` y la cola no retiene memoria al vaciarse | Pasa (`release`, 30 s: 75 MB y +0,10 s de CPU, igual que antes; la cola vacía no retiene memoria) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones tomadas
Aprobadas por el usuario junto con la spec, incluido instalar `vttest` para la comprobación (y desinstalarlo después).

1. **Las respuestas las escribe el hilo de la interfaz, no el hilo que lee del PTY (R11).** El hilo lector no puede esperar a escribir: si una aplicación llena la entrada sin leerla, el lector se bloquearía y la aplicación también (un cuelgue). La interfaz ya escribe las teclas al PTY, así que tiene el mismo problema; en macOS, además, el sistema descarta lo que no cabe en lugar de bloquear. Es la opción más segura. Su coste es pequeño: una consulta se contesta cuando la interfaz atiende el evento de salida, en milisegundos.
2. **Nos identificamos como un VT220 con color y como "uTrr" (R2–R4).** Hay que decir algo en DA1 y DA2. VT220 (`62`) con color (`22`) es lo que dicen terminales modernos parecidos, y no promete funciones que no tenemos (sin gráficos Sixel ni nada ampliado). DA2 `1;10;0` es el equivalente. Si una aplicación necesita más, se añade con su historia.
3. **Se incluyen DSR (`5n`, `6n`) y el tamaño en píxeles (`14t`, `16t`), aunque la historia no los nombra.** `6n` (posición del cursor) lo usan zsh y `vim`, y `vttest` los prueba; los píxeles los piden herramientas de imagen. El coste es pequeño porque la aplicación ya conoce la celda.
4. **La cola se acota a 1 024 bytes (R9).** Una aplicación que pregunta sin parar no debe poder crecer la memoria. Las respuestas más antiguas se conservan y las que no caben se descartan.
5. **`vttest` queda a tu decisión.** Hace falta instalarlo (`brew install vttest`), y no lo hago yo sin que me lo pidas. Los menús 3 (juegos de caracteres) y 4 (ancho doble) no se prueban, porque no están en el incremento 3. Los menús 1, 2 y 6 se ejecutan y lo que falle se anota y se decide, en lugar de prometer un "pasa todo".
