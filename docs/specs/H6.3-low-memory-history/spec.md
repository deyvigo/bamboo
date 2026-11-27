# Spec H6.3 — Historial de bajo consumo

Historia: [incremento-06-historial.md](../../historias/incremento-06-historial.md#h63-historial-de-bajo-consumo)

**Estado: Verificada**

## Alcance
El historial de [H6.1](../H6.1-scrolling/spec.md) guarda cada fila recortada como una asignación propia: 10 000 filas de 200 columnas llenas son unos 16 MB, el doble del presupuesto de 8 MB de [memoria.md](../../memoria.md). Esta historia sustituye el almacén por **bloques de filas**: las filas recientes quedan sin comprimir y, cuando un bloque se llena, se comprime con LZ4 y se descomprime al desplazarse hasta él. Añade el tope en bytes `scrollback-limit` junto al tope en líneas `scrollback-lines`. La API del historial hacia el resto del terminal no cambia: lo que ve la vista, la selección y el renderer es lo mismo.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Reflow de las filas del historial al cambiar el ancho | H6.5 (usará la marca `WRAPLINE` de H6.2, que aquí se conserva) |
| Mover el parseo, la compresión o el dibujado a otro hilo y limitar el render al vsync | H6.4 |
| Comprimir la pantalla en vivo o la alternativa | No se hace: son pequeñas y cambian a cada byte |
| Volcar el historial a disco | No se hace |
| Compartir un tope entre pestañas | Incremento 8 |
| Mostrar el tamaño del historial en la interfaz | No se hace |
| El `footprint` real de la ventana | Lo mide el usuario; se registra en [memoria.md](../../memoria.md) |

## Requisitos
**Almacén (`bamboo-term`)**
- **R1** Las filas que entran en el historial (H6.1 R1 y R5, sin cambios) se guardan en **bloques de 128 filas**. Las filas recientes, menos de un bloque, están en el bloque abierto, sin comprimir. Al llegar a 128 filas el bloque se cierra: sus celdas se comprimen y se guardan con la longitud de cada fila. Cada fila sigue recortada de sus blancos finales (H6.1 R2) y conserva el estilo y las marcas de cada celda, también `WRAPLINE` y `WRAP_PAD` (H6.2).
- **R2** Las celdas de un bloque cerrado se serializan en bytes, **reordenados por planos** (el primer byte de todas las celdas, luego el segundo, y así hasta el octavo) y se comprimen con LZ4 en bloque. Descomprimir devuelve exactamente las mismas celdas, para cualquier carácter, índice de estilo y marca. El código no usa `unsafe`.
- **R3** Leer una celda (`cell(índice, col)`) da lo mismo que antes: en blanco más allá del final de la fila. Una celda del bloque abierto se lee sin coste. Una de un bloque cerrado descomprime ese bloque, y se conservan hasta **2 bloques descomprimidos**, para que dibujar una vista que cruza dos bloques no descomprima en cada celda. Esa caché se libera al volver la vista al final (`display_offset == 0`), al vaciar el historial y al cerrar un bloque descartado.
- **R4** `scrollback-lines` (H6.1 R3) sigue siendo exacto: se conservan las últimas *N* filas, también cuando la más antigua está en un bloque cerrado. Bajar el tope descarta de inmediato las que sobran; subirlo no hace nada. `discarded` y las líneas absolutas (H6.2 R1) cuentan cada fila descartada igual que antes.
- **R5** (decisión 4) `scrollback-limit` es el tope en bytes: el tamaño del historial es lo que ocupan los bloques cerrados (datos comprimidos y longitudes) más el bloque abierto. Al superarlo se descartan las filas más antiguas hasta que se libera un bloque entero, así que el historial puede quedar hasta un bloque por debajo del tope. `0` desactiva el historial. Bajar el tope descarta de inmediato y subirlo no hace nada hasta que lleguen filas. Mandan los dos topes: se descarta por el que se alcance antes.
- **R6** `CSI 3 J` y `ESC c` (H6.1 R4) vacían el historial y liberan toda su memoria, la caché incluida. Con el historial vacío, el almacén no ocupa nada más que su cabecera.
- **R7** `Terminal::history_bytes()` devuelve el tamaño del historial de R5, para los tests y el diagnóstico.

**Configuración**
- **R8** (decisión 5) `scrollback-limit` es un tamaño: un entero seguido de una unidad opcional (`B`, `KB`, `MB` o `GB`, sin distinguir mayúsculas; sin unidad son bytes), con 1 KB = 1024 bytes, de `0` a `4GB`, defecto `10MB`. Sale de `PENDING`, se aplica en caliente (H4.2) y `+show-config` lo escribe con la mayor unidad que lo expresa exacto. Un valor que no cumple da el aviso de siempre con el formato esperado y deja el valor anterior.
- **R9** `Settings` lleva el tope en bytes y un cambio en él se aplica con `Terminal::set_scrollback_limit`, junto al de las líneas (`Changes::scrollback`).

**Memoria**
- **R10** 10 000 filas de 200 columnas llenas de texto ocupan **≤ 8 MB** de heap vivo del historial, con letras aleatorias y con caracteres de ancho doble aleatorios (el peor caso de texto). Escribir 100 000 filas más con el tope alcanzado no hace crecer el heap, y desplazarse por el historial no reserva memoria por frame.

**Documentación**
- **R11** `configuracion.md` (`scrollback-limit` y cómo se combina con `scrollback-lines`), `memoria.md` (la técnica y el registro del incremento 6), `arquitectura.md` si hace falta y `docs/ejemplos/bamboo.conf`.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El códec devuelve lo que recibió | R1, R2 | Tests de `bamboo-term`: ida y vuelta de un bloque con todos los valores de carácter (también los de ancho doble y el cero), estilos, marcas y filas vacías, de ancho 1, 80 y 200 | Cumplido |
| Se lee lo mismo que antes | R1, R3 | Tests de `bamboo-term`: las filas de los bloques cerrados y del abierto, a ambos lados del límite de 128, dan las mismas celdas que el almacén de H6.1; blanco más allá del final de la fila; la vista que cruza dos bloques | Cumplido |
| La caché | R3, R6 | Tests de `bamboo-term` y `dhat`: leer dos bloques no vuelve a descomprimir, la caché no pasa de 2 bloques y se libera al volver al final, al vaciar y al descartar el bloque | Cumplido |
| Tope en líneas | R4 | Los tests de H6.1 (tope exacto, `0`, bajar y subir) pasan sin cambios, y otros con el tope en medio de un bloque cerrado | Cumplido |
| Tope en bytes | R5, R7 | Tests de `bamboo-term`: `history_bytes()` no pasa del tope tras escribir de más, queda a menos de un bloque por debajo; `0` no guarda; bajar descarta, subir no cambia; mandan los dos topes | Cumplido |
| Vaciar | R6 | Tests: `CSI 3 J` y `ESC c` dejan `history_bytes()` en 0 | Cumplido |
| Configuración | R8, R9 | Tests de `bamboo-config`: `10MB`, `512kb`, `1GB`, `1048576`, `0` y los valores inválidos con su aviso; `key =` vacío; `+show-config` y plantilla; sale de `PENDING`; y de `Settings::diff` | Cumplido |
| Memoria | R10 | Test de `dhat` en `bamboo-term`: 10 000 × 200 con letras y con ancho doble ≤ 8 MB, el heap no crece con el tope alcanzado, el historial vacío no asigna y recorrer el historial no asigna por frame | Cumplido |
| Se ve en la ventana real | R3, R5, R8 | Manual con `scripts/scroll.sh 20000` y `scrollback-limit` bajo (por ejemplo `1MB`): recorrer todo el historial, que la rueda y los atajos sigan fluidos, cambiar el tope en caliente | Cumplido |
| Documentación | R11 | `configuracion.md`, `memoria.md`, `bamboo.conf` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Medidas previas
Un experimento con 10 000 filas de 200 columnas (16 MB sin comprimir), LZ4 en bloque de `lz4_flex`, en un Apple M4 en `release`:

| Contenido | Solo LZ4 | Planos + LZ4 |
|---|---|---|
| Letras aleatorias | 5,77 MB | 2,07 MB |
| Caracteres de ancho doble aleatorios | 6,99 MB | 4,07 MB |
| Prosa (palabras repetidas) | 2,71 MB | 0,90 MB |
| Prosa con 7 estilos | 2,76 MB | 0,90 MB |

Bloques de 128 y de 256 filas dan el mismo tamaño. Comprimir las 10 000 filas cuesta unos 4 ms en total y descomprimir un bloque, entre 10 y 120 µs.

## Decisiones que necesito que apruebes
1. **Bloques de 128 filas, con el abierto sin comprimir.** Con 256 el tamaño comprimido es el mismo; 128 deja el bloque abierto en unos 200 KB con 200 columnas y la descompresión en menos de 0,12 ms. Un historial de menos de 128 filas no se comprime.
2. **Reordenar los bytes por planos antes de LZ4.** Una celda son 8 bytes con casi todo ceros (el carácter ocupa sobre todo un byte); LZ4 solo, que busca coincidencias de 4 bytes o más, gasta unos 3 bytes por celda. Con los bytes agrupados por posición los ceros forman rachas largas. La tabla de arriba lo mide: sin ello, 5,8 y 7,0 MB (al borde de los 8 MB, sin margen para el bloque abierto ni la caché); con ello, 2,1 y 4,1 MB. Cuesta unas decenas de líneas.
3. **`lz4_flex` con las funciones seguras (`safe-encode` y `safe-decode`), sin `unsafe` ni C.** Es unas veces más lento que la versión con `unsafe` o que el `lz4` de C, pero las 10 000 filas se comprimen en unos 4 ms y no hay nada que auditar. Es una dependencia nueva de `bamboo-term`.
4. **Dos topes: líneas exactas y bytes por bloques.** `scrollback-lines` sigue exacto como en H6.1. `scrollback-limit` solo libera bloques enteros, así que puede dejar el historial hasta 128 filas por debajo del tope; llevar la cuenta fila a fila obligaría a recomprimir. El tope efectivo es el menor de los dos: con los valores por defecto (10 000 líneas y `10MB`) manda el de líneas, porque 10 000 × 200 comprimidos son menos de 5 MB.
5. **`scrollback-limit` con unidades binarias y de 0 a 4 GB.** `10MB` son 10 485 760 bytes. Es el formato que ya documentaba `configuracion.md` (`10MB`), sin decimales; `0` equivale a `scrollback-lines = 0`. El tope de 4 GB solo evita valores absurdos, igual que el máximo de `scrollback-lines`.
6. **Se comprime en el hilo que lee el PTY, al cerrar un bloque.** Son unos 0,4 µs por fila de media. Mover la compresión a otro hilo es de H6.4, que trata los volcados enormes.
7. **Caché de hasta 2 bloques descomprimidos, que se libera al volver al final.** Mientras lees el historial son unos 0,4 MB con 200 columnas; en la pantalla en vivo, nada. Con una caché de 1 bloque, una vista que cruza dos bloques descomprimiría uno de los dos en cada cambio de fila.
8. **H6.2 se cierra junto con esta historia**, como dijiste: su estado «Verificada» y su `footprint` van en el mismo cambio que el de H6.3, y la historia H6.2 sigue como «En curso» hasta entonces.
