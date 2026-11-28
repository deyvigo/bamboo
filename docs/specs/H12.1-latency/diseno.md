# Diseño H12.1

Enlaces: [spec](spec.md), [arquitectura.md](../../arquitectura.md) (flujo de un frame), [memoria.md](../../memoria.md) (coste de un *drawable*).

## Dónde se engancha
```
bamboo-app    latency.rs (nuevo, sin winit): Histogram (cubetas fijas, percentiles),        R1–R3, R8
                  Probe { key, output } con key_sent / output_arrived / presented
              app.rs: write_to_shell → key_sent (solo desde handle_key);                  R1, R2
                  session_output (pestaña activa) → output_arrived; redraw tras present
                  → presented; exiting → informe final
bamboo-bench  bin `bamboo-bench latency`: PTY con `cat`, Terminal, GridRenderer          R4
                  sin ventana (textura), percentiles
docs          rendimiento.md (nuevo)                                                      R5, R7
```

## La muestra
```
tecla ──shell──► salida ──Bamboo──► present
key_sent         output_arrived     presented
```
- `key_sent` guarda el instante solo si no hay otro pendiente (R1: cuenta la primera tecla sin respuesta).
- `output_arrived` lo apunta la primera salida de la pestaña activa tras la tecla; la salida sin tecla pendiente se ignora.
- `presented`, tras `present` en `redraw`, cierra la muestra si hay salida apuntada. Cambiar de pestaña o de espacio descarta lo pendiente.
- El histograma son `u32` por cubeta (200 de 0,25 ms y una de «más») y el máximo exacto: 3 × ~800 B.

## El banco
- `Pty::spawn` de `/bin/cat`, con la terminal en modo crudo para que el eco sea el de `cat` y no el de la disciplina de línea; o el eco de la disciplina con `cat` leyendo, que es el mismo viaje para un carácter. Se elige el que dé una muestra estable.
- Para cada muestra: `write_all(b"x")`, el lector analiza en su hilo y avisa por un canal; el hilo principal hace `prepare` y un `draw` a una textura de 80×24 celdas, `queue.submit` y `device.poll(Wait)`.
- Calentamiento de 50 muestras que no cuentan; luego 1000.

## Alternativas descartadas
- **`tracing` con *spans* por tecla**: escribe por cada tecla y añade su propio coste a lo que mide.
- **Guardar todas las muestras**: memoria que crece con el uso; el histograma basta para percentiles con 0,25 ms de error.
