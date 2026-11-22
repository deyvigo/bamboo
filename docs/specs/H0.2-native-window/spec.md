# Spec H0.2 — Ventana nativa

Historia: [incremento-00-esqueleto.md](../../historias/incremento-00-esqueleto.md#h02-ventana-nativa)

## Alcance
Al ejecutar `cargo run`, se abre una ventana nativa redimensionable, con el color de fondo por defecto, nítida en HiDPI. Cerrarla termina el proceso con código 0.

## Fuera de alcance
Lectura del color desde el `.conf` (incremento 4), texto, celdas y UI (incrementos posteriores). El color de fondo es una constante en el código.

## Requisitos
- **R1** La ventana se crea con `winit` 0.30 y se dibuja sobre una superficie `wgpu` con backend Metal únicamente (`default-features = false`).
- **R2** La superficie se configura en **píxeles físicos** (`inner_size`), no lógicos.
- **R3** Se reconfigura la superficie en `Resized` y en `ScaleFactorChanged`, de modo que mover la ventana entre pantallas con distinto factor de escala mantiene el contenido nítido.
- **R4** Un tamaño de 0 en cualquier eje (ventana minimizada) no provoca pánico ni reconfiguración; se omite el dibujo hasta que vuelva a haber tamaño.
- **R5** Se dibuja solo cuando hace falta (`RedrawRequested` por resize, cambio de escala, exposición o ventana ocluida que vuelve a ser visible). No hay bucle de redibujo continuo: `ControlFlow::Wait`.
- **R6** El color de fondo por defecto es `#1a1b26` (el del [ejemplo de configuración](../../ejemplos/utrr.conf)), mostrado tal cual: se elige un formato de superficie **no sRGB** para que el hex se vea sin conversión.
- **R7** `CloseRequested` sale del bucle de eventos y el proceso termina con código 0. Los logs van a stderr; en una ejecución normal no aparecen líneas `WARN` ni `ERROR`.
- **R8** La inicialización de GPU vive en `utrr-render` y el bucle de ventana en `utrr-app`. Las versiones de las dependencias se centralizan en `[workspace.dependencies]`.
- **R9** El RSS en reposo se mide y se registra en [memoria.md](../../memoria.md). Objetivo ≤ 25 MB.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Ventana con winit y superficie wgpu (Metal) | R1, R8 | `cargo run` abre la ventana; el log de arranque indica backend `Metal`; `cargo tree -p utrr-render` no incluye `vulkan`, `gles` ni `dx12` | Pendiente |
| Contenido nítido en Retina | R2, R6 | Manual: el tamaño de superficie en el log es `inner_size` (físico) y coincide con `ventana lógica × scale_factor` | Pendiente |
| Se actualiza al cambiar de pantalla con otro factor de escala | R3 | Manual: arrastrar la ventana entre pantallas; el log muestra `ScaleFactorChanged` y la nueva superficie | Pendiente |
| Redimensionable sin fallos | R3, R4 | Manual: redimensionar y minimizar/restaurar sin pánico. Test unitario de la función que acota el tamaño (`0` → omitir) | Pendiente |
| Cerrar termina con código 0 y sin errores | R7 | `cargo run; echo $?` imprime `0` y stderr no contiene `WARN` ni `ERROR` | Pendiente |
| Dibujo solo bajo demanda | R5 | Manual: con la ventana en reposo, CPU ≈ 0 % (`top -pid`) | Pendiente |
| Control de memoria | R9 | `footprint <pid>` con la ventana en reposo, registrado en `memoria.md` | Pendiente |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pendiente |
