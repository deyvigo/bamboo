# Spec H3.4 — Teclas de aplicación y ratón

Historia: [incremento-03-pantalla-completa.md](../../historias/incremento-03-pantalla-completa.md#h34-teclas-de-aplicación-y-ratón)

**Estado: Verificada**

## Alcance
`vim`, `htop`, `less` y `man` piden al terminal cómo quieren recibir las flechas, el teclado numérico, el ratón y el foco, con modos privados (`CSI ? Pm h` y `l`) y `ESC =` / `ESC >`. `Terminal` guarda esos modos; `bamboo-input` traduce teclas y ratón a bytes según ellos; la aplicación (`bamboo-app`) lee los modos y escribe los bytes en el PTY. Esta historia cierra el incremento 3.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Selección con el ratón, copiar y pegar, y `Shift`+ratón para saltarse el reporte (solo se reserva el gesto, ver R10) | Incremento 5 |
| Pegado entre corchetes (`?2004`) | Incremento 5 |
| Historial: la rueda en la pantalla principal no hace nada hasta que exista | Incremento 6 |
| Formatos de ratón `?1005` (UTF-8) y `?1015` (urxvt), y el modo X10 `?9` | Más adelante |
| Reporte de ratón en píxeles (`?1016`) | Más adelante |
| Protocolo de teclado ampliado (kitty, `CSI u`, `modifyOtherKeys`) | [H3.5](../H3.5-kitty-keyboard/spec.md) (kitty); `modifyOtherKeys`, más adelante |
| Cambiar la forma del puntero del ratón | Más adelante |
| `vttest`, menús 1, 2 y 6 (heredado de H3.3) | Cuando exista el tamaño de fuente |

## Requisitos

**Modos (`bamboo-term`)**
- **R1** `Terminal` guarda y expone, en una estructura `InputModes`, cuatro cosas: las flechas de aplicación (DECCKM, `?1`), el teclado numérico de aplicación (DECKPAM `ESC =` activa, DECKPNM `ESC >` desactiva), el reporte de foco (`?1004`) y la rueda como flechas (`?1007`, por defecto activado). Activar o desactivar un modo no daña ninguna fila ni mueve el cursor.
- **R2** El reporte de ratón tiene un nivel (`?1000` clic, `?1002` clic y arrastre, `?1003` todo movimiento) y un formato (`?1006` SGR; sin él, el formato normal). Los tres niveles son excluyentes: el último que se activa manda, y `l` de uno desactiva el reporte solo si era el activo. El formato es independiente del nivel.
- **R3** `ESC c` devuelve todos los modos a su valor inicial: sin flechas ni teclado de aplicación, sin ratón, sin foco, `?1007` activado. Cambiar de pantalla (`?1049` y las otras) no los toca: son del terminal, como el cursor (H3.2 R7).

**Teclas (`bamboo-input`)**
- **R4** DECCKM: con él activado, las flechas sin modificadores se envían `ESC O A/B/C/D` en lugar de `ESC [ A/B/C/D`. Con modificadores se mantiene `ESC [ 1 ; m letra` y las combinaciones de macOS (`cmd`, `alt`) no cambian.
- **R5** Teclado numérico de aplicación: con DECKPAM activado, las teclas del teclado numérico envían `ESC O p`…`ESC O y` (0 a 9), `ESC O M` (intro), `ESC O j` `k` `l` `m` `n` `o` (`*`, `+`, `,`, `-`, `.`, `/`). Con él desactivado, envían su texto, como hasta ahora (el intro, `\r`). Necesita que la aplicación distinga la tecla numérica de la normal.
- **R6** (decisión 2) Teclas de edición y de función, que el demo necesita: `Home`, `End`, `Insert`, `Delete`, `PageUp`, `PageDown` y `F1`–`F12`, con las secuencias de xterm: `ESC [ H` y `ESC [ F` (con DECCKM, `ESC O H` y `ESC O F`), `ESC [ 2 ~`, `3 ~`, `5 ~`, `6 ~`, `F1`–`F4` como `ESC O P/Q/R/S` y `F5`–`F12` como `ESC [ 15 ~`, `17 ~`, `18 ~`, `19 ~`, `20 ~`, `21 ~`, `23 ~`, `24 ~`. Con `shift`, `alt` o `ctrl` llevan el parámetro de modificador de xterm (`ESC [ 1 ; m H`, `ESC [ 3 ; m ~`, `ESC [ 1 ; m P`, `ESC [ 15 ; m ~`).

**Ratón (`bamboo-input` y `bamboo-app`)**
- **R7** Un evento de ratón es una posición en celdas (desde 0), un botón (izquierdo, central, derecho), pulsar, soltar, mover o rueda arriba y abajo, y los modificadores `shift`, `alt` y `ctrl`. `bamboo-input` lo codifica según el nivel y el formato; con nivel desactivado no produce nada.
- **R8** Formato normal: `ESC [ M` seguido de tres bytes `32 + botón`, `33 + columna` y `33 + fila`; soltar usa el botón 3. Las posiciones que no caben en un byte (más allá de la 222, base 0) no producen evento. Formato SGR: `ESC [ < botón ; columna ; fila M` al pulsar y `m` al soltar (con el botón real), con la posición desde 1. Botones: 0, 1 y 2; rueda arriba 64 y abajo 65; `+4` con `shift`, `+8` con `alt` y `+16` con `ctrl`; `+32` en movimiento.
- **R9** Niveles: `?1000` envía pulsar, soltar y rueda. `?1002` añade el movimiento con un botón pulsado. `?1003` añade el movimiento sin botón. El movimiento solo se envía al cambiar de celda, no por cada píxel.
- **R10** (decisión 3) Con `shift` pulsado y el reporte activo, el ratón no se envía a la aplicación: se reserva para la selección (incremento 5). Ahora no hace nada.
- **R11** (decisión 4) Rueda sin reporte de ratón, en la pantalla alternativa y con `?1007` activado: cada línea de rueda envía una flecha arriba o abajo (con DECCKM, la de aplicación). En la pantalla principal, o con `?1007` desactivado, no hace nada. Con reporte de ratón, la rueda se reporta (R9) y no se convierte en flechas.
- **R12** La rueda con desplazamiento fino (el trackpad) se acumula en líneas: no se envía una flecha por cada evento, sino una por cada alto de celda recorrido, y el resto se guarda para el siguiente evento. Cambiar de dirección descarta el resto acumulado.
- **R13** Pulsar o soltar un botón fuera de la zona de texto (el margen) se ignora. Soltar un botón fuera de la ventana se reporta en la última celda conocida, para no dejar la aplicación con el botón pulsado.

**Foco (`bamboo-app`)**
- **R14** Con `?1004` activado, ganar el foco envía `ESC [ I` y perderlo, `ESC [ O`. Con el modo desactivado no se envía nada. Activar el modo no envía el estado actual.

**Memoria**
- **R15** Nada de esto reserva memoria proporcional al uso: los modos son un puñado de bytes, la codificación usa un búfer pequeño y el acumulador de la rueda es un número. El `footprint` en reposo y con `vim` abierto no cambia respecto a H3.3 (registrado en [memoria.md](../../memoria.md)).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Los modos se guardan y se reinician | R1–R3 | Tests de `bamboo-term`: cada modo se activa y desactiva; el último nivel de ratón manda y `l` de otro no lo apaga; el formato es independiente; `?1007` empieza activado; `ESC c` los reinicia; cambiar de pantalla no los toca; no se daña ninguna fila | Pasa (tests de `bamboo-term`) |
| DECCKM | R4 | Tests de `bamboo-input`: las cuatro flechas con y sin DECCKM, con modificadores y las combinaciones de `cmd` y `alt` | Pasa (tests de `bamboo-input`) |
| Teclado numérico de aplicación | R5 | Tests de `bamboo-input`: las 17 teclas con DECKPAM y su texto sin él; una tecla normal con el mismo texto no cambia | Pasa (tests de `bamboo-input`) |
| Teclas de edición y de función | R6 | Tests de `bamboo-input`: cada tecla con y sin modificadores y con DECCKM (`Home`, `End`) | Pasa (tests de `bamboo-input`) |
| Codificación del ratón | R7–R9 | Tests de `bamboo-input`: formato normal y SGR de pulsar, soltar, arrastre, movimiento y rueda con cada nivel; modificadores; el límite de la columna 222 en el formato normal; nivel desactivado sin salida | Pasa (tests de `bamboo-input`) |
| Movimiento y rueda en la aplicación | R9, R11–R13 | Tests de `bamboo-app` con la lógica separada de winit: movimiento solo al cambiar de celda, acumulación de la rueda fina, cambio de dirección, rueda como flechas solo en la pantalla alternativa, `shift` y el margen | Pasa (tests de `pointer.rs` en `bamboo-app`) |
| Foco | R14 | Test de `bamboo-app`: `I` y `O` con el modo y nada sin él | Pasa (test de `pointer.rs`: `focus_bytes`) |
| Mando de la aplicación | R4–R14 | `scripts/keys.sh` en Bamboo: activa cada modo, lee los bytes que llegan y muestra si coinciden con lo esperado al pulsar teclas, hacer clic, arrastrar, usar la rueda y cambiar el foco | Pasa (16 pasos en Bamboo; el teclado numérico con DECKPAM no se pudo pulsar a mano porque el teclado no tiene numpad, y queda cubierto por los tests de `bamboo-input`) |
| Demo del incremento | todos | A mano en Bamboo: `vim` (flechas, `Delete`, `PageUp`, ratón para mover el cursor con `:set mouse=a`), `htop` (flechas, `F10`, clic y rueda), `less` (flechas, rueda, `q`) y `man` (rueda, `q`); la shell vuelve intacta | Pasa en `vim` (flechas, `PageUp`, `PageDown`, rueda y ratón) y `less` (rueda); `htop` no está instalado, y `F10`, el clic y la rueda que necesita los verificó `scripts/keys.sh`. `man` usa `less` |
| Memoria | R15 | `footprint` con `vim` abierto y tras cerrarlo, registrado en [memoria.md](../../memoria.md) | Pasa (32 MB antes, 109 MB con `vim`, 75 MB tras cerrarlo, con el pico de 110 MB de siempre; no vuelve a 32 MB, ver memoria.md) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **Reparto de trabajo (R1, R7).** Los modos viven en `Terminal`; la codificación, en `bamboo-input` (sin dependencia de winit, probada con tests); la aplicación solo traduce eventos de winit y escribe bytes. Es el mismo reparto que ya existe para las teclas.
2. **Añadir `Home`, `End`, `Insert`, `Delete`, `PageUp`, `PageDown` y `F1`–`F12` (R6).** La historia no los nombra, pero hoy no se envían, y sin ellos `htop` (`F10`) y `vim` (`Delete`, `PageUp`) no se pueden usar, y el demo del incremento no pasa. Coste pequeño: una tabla en `bamboo-input`.
3. **`Shift` salta el reporte (R10).** Es la convención de xterm, Ghostty y kitty para poder seleccionar texto en una aplicación con ratón. Ahora solo se reserva el gesto.
4. **La rueda como flechas en la pantalla alternativa (R11).** Lo que dejó pendiente H3.2. Activado por defecto como en Ghostty y kitty (xterm lo trae desactivado); `less` y `man` se pueden recorrer con la rueda sin pedir el ratón.
5. **Sin `?1005`, `?1015` ni `?9` (alcance).** `vim`, `htop` y `less` modernos usan SGR; con `?1006` desactivado se cae al formato normal.
