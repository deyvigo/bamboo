# Diseño H2.2

## Dónde vive cada cosa
| Estado | Dónde | Por qué |
|---|---|---|
| Forma y parpadeo pedidos por la shell | `Terminal` | Es estado de la sesión: lo cambia DECSCUSR y no depende de la ventana. |
| Fase de parpadeo (encendido o apagado) y foco | `utrr-app`, pasados al `Renderer` | Es estado de la ventana: dos ventanas con la misma sesión parpadearían por separado y el foco es de la ventana, no de la shell. |
| Reloj del parpadeo | `utrr-app`, un tipo pequeño y puro | Recibe instantes como argumento, así que se prueba sin esperar. |

La fase **no** va en `Terminal`: el hilo lector tendría que despertarse y bloquear el terminal cada 530 ms, y el *damage* del terminal mezclaría eventos de la shell con eventos de la interfaz.

## DECSCUSR
`csi_dispatch` descarta hoy cualquier secuencia con intermedios que no sea `?`. Se añade el caso `intermediates == b" "` y `action == 'q'`. Un parámetro omitido se trata como `0`, un valor mayor que 6 no cambia nada y una secuencia con `ignore` o con otros intermedios sigue ignorándose. `Terminal` expone `cursor_shape()` y `cursor_blinks()`.

## Dibujo en el *shader*
- La instancia sigue en 20 bytes: el byte de decoraciones de H2.1 usa los bits 0–3 (subrayado y tachado); la forma del cursor usa los bits 4–6 (`0` ninguna, `1` bloque, `2` subrayado, `3` barra, `4` hueco).
- **Bloque**: se mantiene el intercambio de colores en la CPU de H2.1; el *shader* no hace nada especial. Así los tests actuales del bloque siguen valiendo.
- **Subrayado, barra y hueco**: el *shader* pinta una franja o un contorno del color del cursor sobre el resultado del glifo, con el mismo grosor que el subrayado de texto. El color del cursor es global, así que va en los uniformes (el bloque pasa de 32 a 40 bytes) y no en cada instancia.
- Qué cursor se pinta lo decide la CPU: `shape` y `focused` se combinan en `write_row` y solo la celda bajo el cursor lleva bits de cursor.

## Parpadeo sin redibujar filas
Hoy `prepare` reconstruye las filas dañadas del terminal. Para el parpadeo:
1. El renderer guarda `cursor_state` (foco y fase). Si cambia, marca `cursor_dirty`.
2. En `prepare`, si hay `cursor_dirty` y la fila del cursor **no** está ya entre las dañadas, reconstruye **solo la instancia de esa celda** y la sube con `write_buffer` de 20 bytes. Si la fila está dañada, la reconstrucción de la fila ya lo cubre.
3. Si el atlas no tiene hueco para el glifo de esa celda, se recurre a reconstruir la fila entera (el camino que ya resuelve el desbordamiento del atlas).

El terminal no se entera del parpadeo: `damaged_rows` no cambia, y un test comprueba que alternar la fase no reconstruye ninguna fila.

## Temporizador sin espera activa
- Un reloj `Blink` guarda la fase y el siguiente plazo. `reset(ahora)` pone la fase en "encendido" y el plazo en `ahora + 530 ms`; `tick(ahora)` alterna si el plazo venció y devuelve si cambió; `deadline(activo)` devuelve el plazo solo si el cursor es visible, parpadea y la ventana tiene foco.
- En `about_to_wait` la aplicación hace `event_loop.set_control_flow(WaitUntil(plazo))` o `Wait` si no hay plazo. Al vencer, winit llama a `new_events` con `ResumeTimeReached`, la aplicación hace `tick` y pide un redibujado solo si la fase cambió.
- Sin hilo de temporización ni *polling*: el sistema despierta el proceso dos veces por segundo mientras el cursor parpadea, y nunca si no hay nada que animar.

## Reinicio con la escritura
`handle_key`, el evento `Output` y `Focused(true)` llaman a `reset(ahora)`. Con una ráfaga de salida o de teclas, la fase se queda en "encendido" y el plazo se desplaza, de modo que el cursor no parpadea mientras algo cambia.

## `Focused`
`WindowEvent::Focused(bool)` actualiza `focused` en el renderer, reinicia el reloj y pide un redibujado. Sin foco el reloj no tiene plazo y el cursor es un contorno fijo. Informar del foco a las aplicaciones (`?1004`) queda para el incremento 3.

## Alternativas descartadas
- **Fase en `Terminal`**: obliga al hilo lector a despertarse y mezcla estado de la interfaz con el de la sesión (ver arriba).
- **Hilo que envía `UserEvent::Blink`**: un hilo más y un canal por una tarea que el sistema de eventos ya sabe hacer con `WaitUntil`.
- **Reconstruir la fila del cursor en cada cambio**: cumple la historia por poco, pero sube 1,6 KB por cambio para modificar 20 bytes; el coste de una celda es la lectura estricta de "nada más que el cursor".
- **Dibujar el cursor como una segunda pasada con otro *pipeline***: más código y otro *draw* por una sola celda; el byte de decoraciones y el *shader* ya existentes bastan.
- **Ahuecar solo el bloque sin foco**: la historia dice "el cursor se muestra hueco" y se decidió el contorno para las tres formas.

## Memoria y CPU
`Terminal` añade dos bytes; el renderer, un estado pequeño; los uniformes, 8 bytes. El coste de reposo es el despertar de dos veces por segundo; se mide y se registra en [memoria.md](../../memoria.md).

## Para H2.4
La fase de parpadeo viaja como un valor (hoy encendido o apagado) y el cursor se dibuja en el *shader*, así que la animación de H2.4 (altura del cursor entre 0 y 1) se añade sin rehacer esta historia: la fase pasa a ser continua y el temporizador da pasos cortos solo durante la transición.
