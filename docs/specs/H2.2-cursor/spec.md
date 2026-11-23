# Spec H2.2 — Cursor

Historia: [incremento-02-colores-cursor.md](../../historias/incremento-02-colores-cursor.md#h22-cursor)

**Estado: En curso**

## Alcance
El cursor toma la forma que pide la shell con DECSCUSR (bloque, subrayado o barra), con o sin parpadeo; parpadea de verdad en la ventana; y se dibuja hueco cuando la ventana pierde el foco. El parpadeo cuesta una celda por ciclo y no despierta la aplicación cuando no hace falta.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `cursor-style`, `cursor-blink` y `cursor-color` desde el `.conf` (aquí son constantes con los valores por defecto de [configuracion.md](../../configuracion.md): bloque, parpadeo activado) | Incremento 4 |
| Intervalo de parpadeo configurable | Incremento 4 o más adelante |
| Modo de parpadeo `CSI ? 12 h/l` (att610) | Más adelante |
| Cambiar el color del cursor por `OSC 12` | Incremento 10 |
| Informar del foco a las aplicaciones (`CSI ? 1004 h`) | Incremento 3 |
| Guardar y restaurar la forma con `ESC 7` / `ESC 8` | Incremento 3 |
| Cursor de ancho doble sobre caracteres anchos | Incremento 5 |
| Parpadeo del texto (SGR 5 y 6) | Más adelante |
| Animación del parpadeo (estilo *expand* de VS Code, parpadeo suave): aquí el cursor solo se enciende y se apaga | H2.4 |

## Requisitos
**Estado del cursor (`utrr-term`)**
- **R1** `Terminal` guarda la forma del cursor (`CursorShape`: bloque, subrayado, barra) y si parpadea. El valor inicial es bloque con parpadeo.
- **R2** `CSI Ps SP q` (DECSCUSR) cambia la forma y el parpadeo: `0` y `1` bloque con parpadeo, `2` bloque fijo, `3` subrayado con parpadeo, `4` subrayado fijo, `5` barra con parpadeo, `6` barra fija. `Ps` omitido vale `0`. `0` restaura el valor por defecto (R1). Un valor mayor que 6 se ignora sin alterar el estado. Una secuencia con otros intermedios o con `ignore` no cambia nada.
- **R3** `ESC c` restaura la forma y el parpadeo por defecto. `?25l` y `?25h` siguen ocultando y mostrando el cursor, con cualquier forma.
- **R4** Cambiar la forma o el parpadeo daña la fila del cursor, para que se redibuje; no daña nada más.

**Dibujado (`utrr-render`)**
- **R5** Bloque: la celda bajo el cursor intercambia sus colores con el del cursor (como hasta ahora). Subrayado: una franja del color del cursor en la parte inferior de la celda. Barra: una franja del color del cursor en el borde izquierdo. En subrayado y barra el carácter de la celda se dibuja con sus colores normales.
- **R6** El grosor de las franjas y del contorno de R7 es el mismo que el del subrayado de texto de H2.1 (`max(1, round(alto de celda / 16))` píxeles), así que escala con la pantalla.
- **R7** Con la ventana sin foco, el cursor se dibuja como un bloque hueco (solo el contorno, del color del cursor) para cualquier forma, y no parpadea. El carácter bajo el cursor mantiene sus colores normales.
- **R8** El cursor se dibuja en el *shader*: la forma viaja en los bits libres del byte de decoraciones de la instancia y el color del cursor en el bloque de uniformes. La instancia sigue siendo de 20 bytes.
- **R9** El cursor se muestra si el terminal lo tiene visible y, además, la ventana no tiene foco, o el cursor no parpadea, o la fase de parpadeo es "encendido".

**Parpadeo y foco (`utrr-app`)**
- **R10** El parpadeo alterna cada 530 ms (constante). Solo hay temporizador mientras el cursor es visible, parpadea y la ventana tiene foco: en cualquier otro caso el bucle de eventos espera sin plazo (`Wait`), sin despertarse.
- **R11** Pulsar una tecla, recibir salida de la shell o ganar el foco ponen la fase en "encendido" y reinician el plazo, de modo que el cursor no parpadea mientras se escribe.
- **R12** Un cambio de fase o de foco redibuja **solo la celda del cursor**: se sube la instancia de esa celda (20 bytes) y no se reconstruye ninguna fila, salvo que esa fila ya esté dañada por otro motivo. Perder el foco o cambiar la forma también cuestan una celda.
- **R13** Con la ventana en reposo y el cursor parpadeando, la CPU sigue siendo ≈ 0 % (≤ 0,1 % medido) y el RSS con una sesión, ≤ 35 MB.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| DECSCUSR aplicado en cambios de forma y parpadeo | R1–R4 | Tests de `utrr-term`: los siete valores (`0`–`6`), `Ps` omitido, valores fuera de rango y con otros intermedios sin efecto, secuencia partida en trozos, `ESC c`, interacción con `?25l`, daño de la fila del cursor | Pendiente |
| El cursor tiene la forma pedida | R5, R6, R8 | Tests de píxeles fuera de pantalla: bloque (colores intercambiados), subrayado (franja inferior), barra (franja izquierda), grosor igual al del subrayado de texto, carácter bajo el cursor con sus colores en barra y subrayado, instantáneas | Pendiente |
| El parpadeo no fuerza redibujar nada más que el cursor | R9, R12 | Test del renderer: alternar la fase reconstruye 0 filas y sube 1 celda; los píxeles de todas las demás celdas no cambian; con la fila ya dañada no se sube dos veces | Pendiente |
| Temporizador y reinicio con la escritura | R10, R11 | Tests de la lógica de parpadeo con instantes sintéticos: alterna en cada intervalo, sin plazo si no parpadea, sin foco, oculto o con `Wait`, y reinicio a "encendido" con tecla, salida y foco | Pendiente |
| El cursor se muestra hueco cuando la ventana pierde el foco | R7, R9 | Test de píxeles: sin foco, contorno hueco para las tres formas, sin parpadeo, y bloque normal al recuperar el foco. Manual: cambiar de ventana | Pendiente |
| Se ve en la ventana real | R2, R5–R7, R10 | `scripts/cursor.sh` (las seis formas con una pausa) y el modo vi de zsh si está configurado; el cursor parpadea, deja de parpadear al teclear y se vuelve hueco al cambiar de ventana | Pendiente |
| Sin coste en reposo | R13 | `footprint` y CPU en reposo con la aplicación abierta y el cursor parpadeando, registrado en [memoria.md](../../memoria.md) | Pendiente |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pendiente |

## Decisiones
1. **Hueco para todas las formas sin foco (R7).** Decidido: el contorno se usa para las tres formas, como pide la historia.
2. **Intervalo fijo de 530 ms (R10)** y el parpadeo activado por defecto, tal como lo documenta `configuracion.md`. Hoy el cursor no parpadea, así que este cambio se nota al abrir la aplicación. Aprobado junto con la spec.
3. **El parpadeo se reinicia al teclear y con salida (R11).** Es lo habitual (el cursor no desaparece mientras escribes), pero es un requisito que la historia no pide. Aprobado junto con la spec.
