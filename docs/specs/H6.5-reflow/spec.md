# Spec H6.5 — Reflow

Historia: [incremento-06-historial.md](../../historias/incremento-06-historial.md#h65-reflow)

**Estado: Verificada**

## Alcance
Hoy `Terminal::resize` recorta las columnas sobrantes y las rellena con blancos: al estrechar la ventana se pierde la parte derecha de las líneas largas y no vuelve al ensanchar ([H1.3](../H1.3-terminal-size/diseno.md)). Esta historia **re-envuelve** el texto de la pantalla principal y de su historial al cambiar el ancho. Se apoya en dos cosas que ya existen: la marca `WRAPLINE` de [H6.2](../H6.2-selection-clipboard/spec.md) (la última celda de una fila cuyo texto sigue en la siguiente, que distingue una línea larga de un salto de línea) y las filas del historial de [H6.3](../H6.3-low-memory-history/spec.md), que se guardan sin blancos finales y con sus marcas.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Reflow de la pantalla alternativa | No se hace: la aplicación la redibuja entera (`SIGWINCH`) |
| Que el prompt del shell no se duplique al redibujarse tras `SIGWINCH` | Incremento 10 (integración con zsh: marcas de prompt, OSC 133) |
| Reflow de la selección | No se hace: se cancela al redimensionar, como hoy |
| Reflow por frame durante la animación de la barra lateral | Ya cubierto: el terminal se redimensiona una vez al terminar ([interfaz.md](../../interfaz.md)) |
| Hilo propio para el reflow | No se hace (decisión 4) |

## Requisitos
**Líneas lógicas (`bamboo-term`)**
- **R1** Una **línea lógica** es una fila más las siguientes mientras la fila anterior termine en una celda con `WRAPLINE`. Al cambiar el número de columnas de la pantalla principal, cada línea lógica, del historial y de la pantalla (también la que empieza en el historial y sigue en la pantalla), se vuelve a partir en filas del nuevo ancho. Las celdas `WRAP_PAD` (blancos que dejó un carácter ancho que no cabía) no son texto: se quitan al unir y se vuelven a poner donde haga falta.
- **R2** Cada fila de una línea lógica, salvo la última, termina en una celda con `WRAPLINE`. Una fila que ya no continúa en otra (la última de la línea, o una línea que antes se partía y ahora cabe) pierde la marca. El resto de las marcas (`PROTECTED`, `WIDE`, `SPACER`) y el estilo de cada celda se conservan.
- **R3** Los **blancos finales** de una línea lógica no se guardan ni se parten (`Cell::BLANK` al final de la línea; una celda en blanco con otro estilo o con marca sí es contenido). Una línea vacía sigue siendo una fila vacía.
- **R4** Un **carácter de ancho doble** (`WIDE` + `SPACER`) nunca se parte entre dos filas: si la primera mitad cae en la última columna, esa celda se rellena con un blanco `WRAP_PAD`, la fila se marca con `WRAPLINE` y el carácter pasa a la fila siguiente (igual que lo hace el parser). Con una sola columna un carácter ancho no cabe y se sustituye por un blanco.

**Cursor y vista**
- **R5** El cursor, el cursor guardado (DECSC) y la fila de arriba de la vista (si está desplazada hacia atrás) siguen a **su carácter**: se guardan como (línea lógica, posición dentro de ella) y se recolocan en la fila y columna donde queda ese carácter. Un cursor más allá del final del texto (el prompt con un espacio detrás) conserva su distancia: la línea lógica se alarga con blancos hasta él. Un cursor con el salto pendiente (`pending_wrap`) se trata como si estuviera justo después de la última columna.
- **R6** La pantalla se ancla según estuviera llena. Si su último contenido (la última fila no vacía o el cursor) estaba en la **última fila**, se **ancla abajo**: muestra las últimas filas del contenido, así que al ensanchar vuelven filas del historial y al estrechar las de arriba pasan a él. Si no estaba llena (tras un `clear`, un terminal recién abierto), se ancla arriba: la primera fila es la primera de la línea lógica que estaba arriba (si empezaba en el historial, la línea entera pasa a la pantalla) y lo que sobra de arriba va al historial lo justo para que el cursor sea visible; el resto queda en blanco abajo. En los dos casos el cursor queda visible. El cambio de filas en el mismo `resize` se aplica con la regla.
- **R7** El historial queda **coherente**: sus topes (`scrollback-lines` y `scrollback-limit`, H6.3) se respetan con las filas nuevas (se descartan las más antiguas), `history_bytes()` los cuenta, `display_offset` no pasa de `history_len()` y, si la vista estaba desplazada, sigue mostrando arriba la misma línea (R5) en vez de saltar. Una vista en `0` sigue en `0`.
- **R8** La **pantalla alternativa** no se re-envuelve: se recorta y rellena como hoy. Con ella activa, la pantalla principal que quedó aparte sí se re-envuelve junto con el historial y su cursor guardado.
- **R9** Si el ancho no cambia y las filas **no aumentan** (o no hay historial), no se toca el historial ni se re-envuelve nada: las filas de arriba pasan al historial como hoy. Si las filas **aumentan** y hay historial, la pantalla se coloca con la regla de R6: una pantalla llena recupera filas del historial y deja el cursor abajo. Un salto de línea pendiente del cursor sigue pendiente.

**Coste**
- **R10** El reflow recorre el historial bloque a bloque (cada bloque se descomprime una vez) y escribe el historial nuevo sin copiar todo el anterior a un `Vec`: el pico de memoria es el historial viejo más el nuevo, no una copia sin comprimir. 10 000 filas de 200 columnas se re-envuelven en **≤ 30 ms** (`release`), y reflujar con el historial vacío no asigna memoria que crezca con el uso.
- **R11** Al cambiar el ancho y volver al original, las **líneas lógicas** quedan iguales (salvo lo que los topes del historial hayan descartado). Las filas también, mientras el contenido de la pantalla quepa en ella al ancho intermedio; si se desborda al historial, al volver la pantalla sigue anclada a su primera línea (decisión 2) y el cursor queda más arriba, con blanco debajo.

**Aplicación y documentación**
- **R12** `Terminal::resize` documenta el reflow y `resize_grid` del renderer y el PTY no cambian. `docs/arquitectura.md` y `docs/memoria.md` (técnica y registro del incremento 6) se actualizan; se anota el límite del prompt de zsh (incremento 10).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Las líneas largas se re-envuelven al estrechar y ensanchar | R1, R2, R3 | Tests de `bamboo-term`: una línea de 100 caracteres a 80 → 40 → 120 → 80 columnas da las filas esperadas con sus `WRAPLINE`; las líneas con salto de línea no se unen; blancos finales y estilos | Cumplido |
| Ida y vuelta | R11 | Test de `bamboo-term`: texto de varias líneas, pantalla e historial, `80 → 33 → 80` y `80 → 120 → 80` dan las mismas filas | Cumplido |
| La pantalla alternativa no se re-envuelve | R8 | Test: con la alternativa activa se recorta; al salir, la principal está re-envuelta con su cursor | Cumplido |
| El cursor sigue a su carácter | R5 | Tests: cursor en medio de una línea larga, tras el final, con `pending_wrap`, y el cursor guardado | Cumplido |
| Los anchos dobles no se parten | R4 | Tests: texto CJK y emoji a todos los anchos de 1 a 20 columnas: ninguna fila acaba en un `WIDE` ni empieza en un `SPACER`; `WRAP_PAD` donde corresponde; ida y vuelta | Cumplido |
| El historial es coherente y el alto trae filas | R6, R7, R9 | Tests: líneas que cruzan el borde historial/pantalla, topes, `display_offset` y vista desplazada, cambio de solo filas | Cumplido |
| Coste y memoria | R10 | `reflow_of_a_full_history_stays_under_budget` (10 000 × 200, `cargo test --release`: ≈ 15 ms el primero y 5–10 ms los siguientes) y `dhat` (`tests/reflow_memory.rs`): historial vacío sin asignaciones, pico acotado, el heap final no crece tras 100 reflows | Cumplido |
| Se ve en la ventana real | R1, R5, R6 | Manual: `scripts/scroll.sh`, un `cat` de líneas largas, arrastrar el borde y estrechar/ensanchar; el texto, el cursor y la rueda siguen coherentes | Cumplido |
| Documentación | R12 | `arquitectura.md`, `memoria.md`, doc de `resize` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

Los tests de `bamboo-term` que hoy fijan el comportamiento sin reflow (`resize_truncates_columns_and_rows` de `Grid` se queda, porque `Grid::resize` sigue siendo el recorte de la pantalla alternativa; los de `Terminal` que estrechan columnas con texto) se actualizan a lo nuevo.

## Decisiones que necesito que apruebes
1. **Se re-envuelve todo el contenido de golpe** (historial y pantalla), no solo lo visible. Es lo que hacen los terminales con historial y evita estados mixtos (filas del historial a dos anchos). El coste es el de R10; si la medida lo supera, se vuelve a esta decisión antes de seguir.
2. **Anclaje según estuviera llena la pantalla** (R6; cambiada tras probar con Ghostty y `scripts/scroll.sh`, que ancla abajo y va trayendo historial al agrandar). Una pantalla llena se ancla abajo; una que no lo estaba (tras un `clear`) se ancla arriba, para que ensanchar no deshaga el `clear` trayendo el historial encima.
3. **El cursor y la vista siguen a su carácter** con una posición (línea lógica, desplazamiento) (R5), no a su fila y columna. Es la única forma de que el cursor no caiga en medio de otra cosa al cambiar el ancho.
4. **Todo en el hilo que llama a `resize`** (el principal), con el `Terminal` retenido durante el reflow. Con la equidad de H6.4 el hilo lector espera ese rato; es un solo evento por cambio de columnas y el límite es el de R10. Un hilo aparte añadiría memoria y complejidad.
5. **Un carácter ancho que no cabe en 1 columna se sustituye por un blanco** (R4), como ya hace `Grid::resize` al recortar.
6. **El redibujo del prompt de zsh tras `SIGWINCH` queda como límite conocido**: el shell vuelve a pintar el prompt desde donde cree que está, y con el texto re-envuelto puede dejar una línea repetida. Se resuelve en el incremento 10 con las marcas de prompt, no aquí.
