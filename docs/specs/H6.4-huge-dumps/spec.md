# Spec H6.4 — Volcados enormes

Historia: [incremento-06-historial.md](../../historias/incremento-06-historial.md#h64-volcados-enormes)

**Estado: Verificada**

## Alcance
Hoy el parseo ya ocurre en el hilo que lee el PTY y el hilo principal solo dibuja cuando hay *damage* (los avisos `Output` se agrupan con una bandera atómica). Lo que falla con un `cat` de un archivo enorme es la **exclusión mutua**: el hilo lector toma el `Mutex` del `Terminal` por cada lectura de 64 KB y lo vuelve a tomar al instante; el `Mutex` de `std` no es justo, así que el hilo principal (dibujar, teclas, ratón, cerrar) espera a que el volcado termine. Medido con un lector que parsea en bucle y un hilo que pide el cierre cada 16 ms: **hasta 363 ms de espera** por cada vez. Esta historia reparte el `Terminal` con equidad y deja explícito el límite de un frame por vsync.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Acelerar el parser (hoy ≈ 78 MB/s con SGR en cada línea, en un Apple M4 en `release`) | No se hace: no bloquea la interfaz |
| Mover la compresión del historial a otro hilo | No se hace (decisión 3) |
| Descartar bytes o saltar frames de la salida del programa | No se hace: el programa nunca pierde salida |
| Una cola entre el lector y el parser | No se hace: añade memoria y no cambia la espera |
| Varias pestañas con un hilo de render | Incremento 8 |
| Reflow | H6.5 |

## Requisitos
**Reparto del terminal (`bamboo-app`)**
- **R1** El hilo lector parsea cada lectura del PTY en **trozos de a lo sumo 8 KB**, tomando el `Terminal` por trozo y soltándolo entre uno y otro. El parser conserva su estado entre trozos, así que una secuencia partida entre dos trozos se interpreta igual que sin partir (también una UTF-8 partida).
- **R2** Un hilo que pide el `Terminal` para la interfaz se anota antes de pedirlo (`ui_waiting`) y se borra al tenerlo. Mientras haya alguno anotado, el lector **no toma** el `Terminal` entre trozos: cede el hilo hasta que no quede ninguno. La espera de la interfaz por el `Terminal` queda acotada por lo que tarda en parsear **un trozo** (< 1 ms con 8 KB), no por el volcado.
- **R3** Un volcado no pierde ni reordena bytes ni cambia el resultado: el `Terminal` queda igual que tras parsear la misma entrada de una sola vez, y el rendimiento del parseo no baja más de un 5 % respecto a trozos de 64 KB.
- **R4** El lector sigue sin asignar memoria por lectura (buffer fijo de 64 KB, [memoria.md](../../memoria.md)) y sin hilos nuevos.

**Frames (`bamboo-render`, `bamboo-app`)**
- **R5** El modo de presentación es **Fifo (vsync)** y se elige de forma explícita, no por ser el primero que ofrece la GPU; si la superficie no lo ofrece se usa el primero y se registra. Con el volcado en marcha se dibuja **como mucho un frame por vsync**: los `Output` que lleguen mientras se presenta un frame se agrupan en el siguiente.
- **R6** Dibujar el terminal retiene el `Terminal` solo mientras se construyen las instancias (como hoy), nunca durante `present()`.

**Respuesta de la interfaz**
- **R7** Durante un volcado de varios segundos responden: cerrar la ventana, `ctrl+c` (que interrumpe el volcado), el desplazamiento y los atajos de la ventana. Las teclas se escriben al PTY sin esperar al volcado.

**Medición y documentación**
- **R8** `scripts/dump.sh [MB]` genera un volcado de texto (con SGR y líneas largas y cortas) para probar a mano.
- **R9** `memoria.md` (la técnica y el registro del incremento), `arquitectura.md` (flujo de un frame y modelo de hilos) y el registro de la medición de la espera.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El lector cede el terminal | R1, R2 | Test de `bamboo-app` con el lector real sobre 100 MB: la espera máxima de un hilo que pide el `Terminal` cada 16 ms es < 5 ms (antes ≈ 360 ms) | Cumplido |
| El resultado no cambia | R1, R3 | Test de `bamboo-term` y de `bamboo-app`: entrada con CSI, OSC y UTF-8 partidos en cada posición da la misma pantalla e historial que de una vez | Cumplido |
| Rendimiento del parseo | R3 | Medida con 64 MB de texto (con y sin SGR), trozos de 8 KB frente a 64 KB, registrada en `memoria.md` | Cumplido |
| Sin asignaciones por lectura | R4 | Test de `dhat` en `bamboo-term`: parsear 13 MB en trozos con el historial lleno no hace crecer el heap | Cumplido |
| Un frame por vsync | R5, R6 | Test de la elección del modo (Fifo si está; si no, el primero) y revisión de que `present()` queda fuera del bloqueo | Cumplido |
| La interfaz responde | R7 | Manual con `scripts/dump.sh 1000`: `ctrl+c` corta en < 1 s, cerrar la ventana cierra, la rueda y `cmd+Home` / `cmd+End` responden durante el volcado | Cumplido |
| Documentación | R8, R9 | `scripts/dump.sh`, `memoria.md`, `arquitectura.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Medidas previas
Apple M4, `release`, 300 000 líneas de ~94 bytes (28 MB), un lector que parsea con el `Mutex` de `std` y un hilo que lo pide cada 16 ms:

| Reparto | Trozo | Espera máxima | Rendimiento |
|---|---|---|---|
| Actual (`Mutex` sin equidad) | 64 KB | **363 ms** | 79 MB/s |
| Actual | 4 KB | 196 ms | — |
| Con `ui_waiting` | 64 KB | 0,8 ms | 76–81 MB/s |
| Con `ui_waiting` | 8 KB | 0,11 ms | 77–78 MB/s |
| Con `ui_waiting` | 2 KB | 0,04 ms | 76–78 MB/s |

Trocear solo no basta (196 ms con 4 KB): lo que arregla la espera es que el lector ceda cuando la interfaz espera.

## Decisiones que necesito que apruebes
1. **Equidad con una bandera atómica (`ui_waiting`) en `bamboo-app`, sin dependencias nuevas.** La alternativa es `parking_lot` (su `Mutex` ofrece equidad eventual, ≈ 1 ms): una dependencia y más binario por algo que son unas 20 líneas. Todos los accesos de la interfaz pasan ya por `lock()`, así que el cambio queda en un solo sitio.
2. **Trozos de 8 KB.** Con 64 KB la espera es de 0,8 ms y con 2 KB de 0,04 ms, sin coste de rendimiento medible en ninguno; 8 KB (0,11 ms) deja margen y mantiene bajo el número de tomas del `Mutex`.
3. **La compresión del historial se queda en el hilo lector** (H6.3, decisión 6). Sale a unos 0,4 µs por fila: a 78 MB/s son unas 800 000 líneas por segundo, es decir, un 0,3 s de cada 100 MB, y ya cuenta en la medida. Un hilo aparte añadiría memoria y complejidad sin quitar espera, porque ahora la espera no depende de la compresión.
4. **No hay límite de velocidad de lectura ni salto de frames del parser.** El lector va tan rápido como el parser; la interfaz toma su turno entre trozos y dibuja a la cadencia del vsync (Fifo). Un `cat` termina cuanto antes y se dibuja lo último.
5. **`ctrl+c` no necesita código nuevo**: el terminal de líneas del kernel entrega la señal al proceso aunque nadie lea. Solo hace falta que la interfaz llegue a procesar la tecla (R2), y por eso se prueba a mano en R7.
