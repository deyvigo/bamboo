# Spec H2.2 — Cursor

Historia: [incremento-02-colores-cursor.md](../../historias/incremento-02-colores-cursor.md#h22-cursor)

**Estado: Verificada**

## Alcance
El cursor toma la forma que pide la shell con DECSCUSR (bloque, subrayado o barra), con o sin parpadeo; parpadea de verdad en la ventana; y se dibuja hueco cuando la ventana pierde el foco. El parpadeo no sube ningún dato a la GPU y no despierta la aplicación cuando no hay nada que animar (sin foco, cursor fijo u oculto).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `cursor-style`, `cursor-blink` y `cursor-color` desde el `.conf` (aquí son constantes con los valores por defecto de [configuracion.md](../../configuracion.md): bloque, parpadeo activado) | Incremento 4 |
| Intervalo de parpadeo configurable | Incremento 4 o más adelante |
| Modo de parpadeo `CSI ? 12 h/l` (att610) | Más adelante |
| Cambiar el color del cursor por `OSC 12` | Incremento 10 |
| Informar del foco a las aplicaciones (`CSI ? 1004 h`) | Incremento 3 |
| Guardar y restaurar la forma con `ESC 7` / `ESC 8` | No se hace: la forma es del terminal y no la guarda `ESC 7`, como en xterm (decisión 1 de [H3.1](../H3.1-scroll-regions/spec.md)) |
| Cursor de ancho doble sobre caracteres anchos | Incremento 5 |
| Configurar el plazo de inactividad (`cursor-blink-timeout`); el mecanismo ya existe en el reloj y aquí vale `None`: el cursor parpadea siempre mientras la ventana tiene foco | Incremento 4 o más adelante |
| Parpadeo del texto (SGR 5 y 6) | Más adelante |
| Animación del parpadeo (estilo *expand* de VS Code, parpadeo suave): aquí el cursor solo se enciende y se apaga | H2.4 |

## Requisitos
**Estado del cursor (`bamboo-term`)**
- **R1** `Terminal` guarda la forma del cursor (`CursorShape`: bloque, subrayado, barra) y si parpadea. El valor inicial es bloque con parpadeo.
- **R2** `CSI Ps SP q` (DECSCUSR) cambia la forma y el parpadeo: `0` y `1` bloque con parpadeo, `2` bloque fijo, `3` subrayado con parpadeo, `4` subrayado fijo, `5` barra con parpadeo, `6` barra fija. `Ps` omitido vale `0`. `0` restaura el valor por defecto (R1). Un valor mayor que 6 se ignora sin alterar el estado. Una secuencia con otros intermedios o con `ignore` no cambia nada.
- **R3** `ESC c` restaura la forma y el parpadeo por defecto. `?25l` y `?25h` siguen ocultando y mostrando el cursor, con cualquier forma.
- **R4** Cambiar la forma o el parpadeo daña la fila del cursor, para que se redibuje; no daña nada más.

**Dibujado (`bamboo-render`)**
- **R5** Bloque: la celda bajo el cursor intercambia sus colores con el del cursor (como hasta ahora). Subrayado: una franja del color del cursor en la parte inferior de la celda. Barra: una franja del color del cursor en el borde izquierdo. En subrayado y barra el carácter de la celda se dibuja con sus colores normales.
- **R6** El grosor de las franjas y del contorno de R7 es el mismo que el del subrayado de texto de H2.1 (`max(1, round(alto de celda / 16))` píxeles), así que escala con la pantalla.
- **R7** Con la ventana sin foco, el cursor se dibuja como un bloque hueco (solo el contorno, del color del cursor) para cualquier forma, y no parpadea. El carácter bajo el cursor mantiene sus colores normales.
- **R8** La rejilla se dibuja siempre **sin cursor**. El cursor es un segundo `draw` de una sola instancia, con su propio buffer de 20 bytes que contiene la celda bajo el cursor ya resuelta. La forma viaja en los bits libres del byte de decoraciones de esa instancia (el *shader* pinta las franjas y el contorno) y el color del cursor en el bloque de uniformes. La instancia sigue siendo de 20 bytes.
- **R9** El segundo `draw` se hace si el terminal tiene el cursor visible y, además, la ventana no tiene foco, o el cursor no parpadea, o la fase de parpadeo es "encendido". Es una decisión al dibujar, no al preparar los datos.

**Parpadeo y foco (`bamboo-app`)**
- **R10** El parpadeo alterna cada 530 ms (constante) y no se detiene mientras el cursor sea visible, parpadee y la ventana tenga foco. Solo hay temporizador en ese caso: en cualquier otro (sin foco, cursor fijo u oculto) el bucle de eventos espera sin plazo (`Wait`).
- **R11** Pulsar una tecla, recibir salida de la shell o ganar el foco ponen la fase en "encendido" y reinician el intervalo: el cursor no parpadea mientras se escribe.
- **R12** Alternar la fase de parpadeo **no sube ningún dato**: no reconstruye filas ni escribe en ningún buffer; solo cambia si se hace el segundo `draw`. El buffer del cursor se reescribe (20 bytes) únicamente cuando cambia su posición, su forma, el foco o el contenido de su fila.
- **R13** Con la ventana sin foco, o con el cursor fijo u oculto, la CPU en reposo es ≈ 0 % y el RSS con una sesión, ≤ 35 MB. Con foco y el cursor parpadeando, el `footprint` sube por la memoria de trabajo de la GPU al presentar frames periódicos (~74 MB medido): es una **excepción aceptada** al presupuesto, registrada en [memoria.md](../../memoria.md).

## Límite conocido: coste del parpadeo
Presentar un frame cada 530 ms mantiene residente memoria de trabajo del driver de la GPU en macOS (en `main`, tras el pico de arranque de 110 MB, se libera al quedar inactiva). Medido en `release`, con la ventana en reposo: sin parpadeo, ≈ 30 MB; presentando frames sin escribir ningún dato, 73 MB; presentando y escribiendo un buffer por frame, 109 MB (una sola `queue.write_buffer` de 20 bytes cuesta unos 36 MB). Por eso el parpadeo no escribe nada (R12). Un prototipo que lo detenía a los 10 s sin actividad devolvía el `footprint` a 29–32 MB (medido en una sesión y en la ventana real del usuario), pero se decidió que el cursor parpadee siempre y aceptar el coste; el plazo se conserva en el código como `Option<Duration>` con valor `None`, a la espera del `.conf` (`cursor-blink-timeout`).

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| DECSCUSR aplicado en cambios de forma y parpadeo | R1–R4 | Tests de `bamboo-term`: los siete valores (`0`–`6`), `Ps` omitido, valores fuera de rango y con otros intermedios sin efecto, secuencia partida en trozos, `ESC c`, interacción con `?25l`, daño de la fila del cursor | Pasa (12 tests de `bamboo-term`) |
| El cursor tiene la forma pedida | R5, R6, R8 | Tests de píxeles fuera de pantalla: bloque (colores intercambiados), subrayado (franja inferior), barra (franja izquierda), grosor igual al del subrayado de texto, carácter bajo el cursor con sus colores en barra y subrayado, instantáneas | Pasa (tests de píxeles de `bamboo-render`: bloque, subrayado, barra, grosor, glifo bajo el cursor, solo cambia la celda del cursor; instantáneas revisadas) |
| El parpadeo no fuerza redibujar nada más que el cursor | R9, R12 | Test del renderer: alternar la fase no reconstruye filas ni escribe el buffer del cursor (contadores a cero); los píxeles de todas las demás celdas no cambian; mover el cursor o cambiar el foco escriben 1 vez | Pasa (tests del renderer: alternar la fase, 20 veces seguidas, deja los contadores a cero; mover el cursor o cambiar el foco escriben 1 vez; el glifo del cursor sobrevive a un reinicio del atlas) |
| Temporizador y reinicio con la escritura | R10, R11 | Tests de la lógica de parpadeo con instantes sintéticos: alterna en cada intervalo, sin plazo si no parpadea, sin foco u oculto, la actividad (tecla, salida, foco) reinicia la fase y el intervalo, y el plazo opcional (vence, se reinicia, deja el cursor encendido; sin plazo parpadea siempre) | Pasa (tests de `bamboo-app` con instantes sintéticos: alterna en cada intervalo, un intervalo largo alterna una sola vez, la actividad reinicia la fase y el intervalo, sin plazo si no parpadea) |
| El cursor se muestra hueco cuando la ventana pierde el foco | R7, R9 | Test de píxeles: sin foco, contorno hueco para las tres formas, sin parpadeo, y bloque normal al recuperar el foco. Manual: cambiar de ventana | Pasa en tests de píxeles (contorno hueco para las tres formas, sin parpadeo, bloque al recuperar el foco); y comprobado a mano en la ventana real |
| Se ve en la ventana real | R2, R5–R7, R10 | `scripts/cursor.sh` (las seis formas con una pausa) y el modo vi de zsh si está configurado; el cursor parpadea, deja de parpadear al teclear y se vuelve hueco al cambiar de ventana | Pasa (comprobado por el usuario en la ventana real) |
| Memoria y CPU | R13 | `footprint` y CPU con la aplicación abierta: sin foco o con el cursor fijo (≤ 35 MB, ≈ 0 %) y parpadeando con foco (excepción documentada), registrado en [memoria.md](../../memoria.md) | Pasa (74 MB parpadeando con foco, ≈ 30 MB sin foco; ver memoria.md) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones
1. **Hueco para todas las formas sin foco (R7).** Decidido: el contorno se usa para las tres formas, como pide la historia.
2. **Intervalo fijo de 530 ms (R10)** y el parpadeo activado por defecto, tal como lo documenta `configuracion.md`. Hoy el cursor no parpadea, así que este cambio se nota al abrir la aplicación. Aprobado junto con la spec.
3. **El parpadeo se reinicia al teclear y con salida (R11).** Es lo habitual (el cursor no desaparece mientras escribes), pero es un requisito que la historia no pide. Aprobado junto con la spec.
4. **Cursor en un segundo `draw` sin escrituras (R8, R12).** Aprobado tras medir el coste de escribir un buffer por frame (ver el límite conocido).
5. **El cursor parpadea siempre con foco (R10, R13), aceptando ~74 MB.** Decidido por el usuario tras medir que un plazo de inactividad de 10 s devolvía la memoria a ~30 MB: prefiere el parpadeo continuo, como el de VS Code, a ahorrar esa memoria.
