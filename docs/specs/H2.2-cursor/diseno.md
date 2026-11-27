# Diseño H2.2

## Dónde vive cada cosa
| Estado | Dónde | Por qué |
|---|---|---|
| Forma y parpadeo pedidos por la shell | `Terminal` | Es estado de la sesión: lo cambia DECSCUSR y no depende de la ventana. |
| Fase de parpadeo (encendido o apagado) y foco | `bamboo-app`, pasados al `Renderer` | Es estado de la ventana: dos ventanas con la misma sesión parpadearían por separado y el foco es de la ventana, no de la shell. |
| Reloj del parpadeo | `bamboo-app`, un tipo pequeño y puro | Recibe instantes como argumento, así que se prueba sin esperar. |

La fase **no** va en `Terminal`: el hilo lector tendría que despertarse y bloquear el terminal cada 530 ms, y el *damage* del terminal mezclaría eventos de la shell con eventos de la interfaz.

## DECSCUSR
`csi_dispatch` descarta hoy cualquier secuencia con intermedios que no sea `?`. Se añade el caso `intermediates == b" "` y `action == 'q'`. Un parámetro omitido se trata como `0`, un valor mayor que 6 no cambia nada y una secuencia con `ignore` o con otros intermedios sigue ignorándose. `Terminal` expone `cursor_shape()` y `cursor_blinks()`.

## Dibujo en el *shader*
- La instancia sigue en 20 bytes: el byte de decoraciones de H2.1 usa los bits 0–3 (subrayado y tachado); la forma del cursor usa los bits 4–6 (`0` ninguna, `1` bloque, `2` subrayado, `3` barra, `4` hueco).
- **Bloque**: se mantiene el intercambio de colores en la CPU de H2.1.
- **Subrayado, barra y hueco**: el *shader* pinta una franja o un contorno del color del cursor sobre el resultado del glifo, con el mismo grosor que el subrayado de texto. El color del cursor es global, así que va en los uniformes (el bloque pasa de 32 a 40 bytes).

## El cursor es un segundo `draw`
La rejilla se escribe siempre **sin cursor**. El cursor es una instancia aparte, en un buffer propio de 20 bytes, que se dibuja con un segundo `draw` encima de la rejilla (la instancia es una celda entera y opaca, con su glifo y sus colores, así que tapa la celda de la rejilla).

- Qué contiene la instancia: la celda bajo el cursor resuelta como siempre, con el bloque como colores intercambiados y con los bits de forma para el resto; sin foco, los bits del contorno hueco.
- Cuándo se reescribe (20 bytes): al cambiar la posición, la forma, el foco, o cuando la fila del cursor se reconstruye (el carácter de debajo pudo cambiar), o tras redimensionar o cambiar la escala. El renderer compara una clave (fila, columna, forma, foco) con la del último frame.
- Cuándo se dibuja: si el terminal tiene el cursor visible y, además, no hay foco, o no parpadea, o la fase es "encendido". La fase **no** pasa por ningún buffer: alternarla solo cambia si se hace el segundo `draw`.
- Si el atlas está lleno al resolver el glifo del cursor se dibuja la celda en blanco (el camino de las filas, que ya reconstruye el atlas, se ejecuta antes).

## Parpadeo sin subir nada
Alternar la fase llama a `set_blink_on` (un booleano) y la aplicación pide un redibujado. En `prepare` no hay ninguna fila dañada y la clave del cursor no cambió, así que no se escribe nada; en `draw` se decide si se hace el segundo `draw`. El terminal no se entera del parpadeo: `damaged_rows` no cambia.

## Temporizador sin espera activa
- Un reloj `Blink` guarda la fase, el siguiente cambio y el instante de la última actividad. `reset(ahora)` (actividad) pone la fase en "encendido" y reinicia el intervalo y el plazo; `tick(ahora)` alterna si el intervalo venció y devuelve si cambió; `expired(ahora)` dice si pasó el plazo de inactividad; `settle()` deja el cursor encendido al detenerse; `deadline(activo, ahora)` devuelve el menor entre el siguiente cambio y el fin del plazo, o `None` si el cursor no es visible, no parpadea, no hay foco o el plazo venció.
- El plazo es `Option<Duration>` y la aplicación usa `None` (`BLINK_TIMEOUT`): el parpadeo no se detiene nunca. El mecanismo queda probado y listo para que el `.conf` (`cursor-blink-timeout`) le dé un valor sin tocar el reloj.
- En `about_to_wait` la aplicación hace `event_loop.set_control_flow(WaitUntil(plazo))` o `Wait` si no hay plazo. Al vencer, winit llama a `new_events` con `ResumeTimeReached`, la aplicación hace `tick` y pide un redibujado solo si la fase cambió.
- Sin hilo de temporización ni *polling*: el sistema despierta el proceso dos veces por segundo mientras el cursor parpadea con foco, y nunca si no hay nada que animar.

## Reinicio con la escritura
`handle_key`, el evento `Output` y `Focused(true)` llaman a `reset(ahora)`: la fase vuelve a "encendido" y se reinician el intervalo y el plazo (si lo hay, se reactiva el parpadeo que se había detenido). Con un plazo, al vencer `advance_blink` deja el cursor encendido y el bucle vuelve a `Wait`. Con una ráfaga de salida o de teclas, el cursor no parpadea mientras algo cambia.

## `Focused`
`WindowEvent::Focused(bool)` actualiza `focused` en el renderer, reinicia el reloj y pide un redibujado. Sin foco el reloj no tiene plazo y el cursor es un contorno fijo. Informar del foco a las aplicaciones (`?1004`) queda para el incremento 3.

## Alternativas descartadas
- **Fase en `Terminal`**: obliga al hilo lector a despertarse y mezcla estado de la interfaz con el de la sesión (ver arriba).
- **Hilo que envía `UserEvent::Blink`**: un hilo más y un canal por una tarea que el sistema de eventos ya sabe hacer con `WaitUntil`.
- **Reconstruir la fila del cursor en cada cambio**: sube 1,6 KB por cambio para modificar 20 bytes.
- **Subir solo la celda del cursor en cada cambio de fase** (la primera versión de esta historia): funciona, pero una sola `queue.write_buffer` de 20 bytes por frame costó unos 36 MB de `footprint` (109 MB con ella frente a 73 MB presentando los mismos frames sin escribir). Se sustituye por el segundo `draw` sin escrituras.
- **Detener el parpadeo a los 10 s sin actividad**: se implementó y midió. Presentar un frame cada 530 ms mantiene ~42 MB de memoria de la GPU residentes (Ghostty muestra una diferencia parecida al perder el foco) y detener el parpadeo devolvía el `footprint` a 29–32 MB. Se descartó por decisión del usuario: prefiere que el cursor parpadee siempre, como en VS Code, y aceptar el coste. Se podrá reintroducir como `cursor-blink-timeout` (incremento 4).
- **Dibujar el cursor como una segunda pasada con otro *pipeline***: más código y otro *draw* por una sola celda; el byte de decoraciones y el *shader* ya existentes bastan.
- **Ahuecar solo el bloque sin foco**: la historia dice "el cursor se muestra hueco" y se decidió el contorno para las tres formas.

## Memoria y CPU
Medido en `release`, ventana en reposo, sesión de 30 s:

| Situación | `footprint` | CPU en 30 s |
|---|---|---|
| `main`, sin parpadeo | 29–31 MB | 0,00 s |
| Primera versión: se sube la celda del cursor en cada cambio | 109–110 MB | +0,11 s (≈ 0,37 %) |
| Presentar frames periódicos sin escribir nada (experimento) | 73 MB | +0,10 s |
| Una escritura ficticia de 20 bytes por frame (experimento) | 109 MB | +0,12 s |

| Versión final: cursor en un segundo `draw` sin escrituras, parpadeando con foco | 74–75 MB | ≈ 0,2 % |
| Prototipo con parada a los 10 s de inactividad, tras detenerse (descartado) | 29–32 MB | sin cambios |
| Versión final sin foco | ≈ 30 MB | sin cambios |

`Terminal` añade dos bytes y los uniformes, 8. Medido en dos ejecuciones con la resolución de `ps` (10 ms). Las mediciones de la ventana real del usuario coincidieron con las de esta sesión (109 MB la primera versión, 74 y 32 MB el prototipo con parada).

## Para H2.4
La fase de parpadeo viaja como un valor (hoy encendido o apagado) y el cursor se dibuja en el *shader*, así que la animación de H2.4 (altura del cursor entre 0 y 1) se añade sin rehacer esta historia: la fase pasa a ser continua y el temporizador da pasos cortos solo durante la transición.
