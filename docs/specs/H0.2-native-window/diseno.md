# Diseño H0.2

## Dependencias
Centralizadas en `[workspace.dependencies]`:

| Crate | Versión | Notas |
|---|---|---|
| `winit` | `0.30` | Es la versión fijada en [arquitectura.md](../../arquitectura.md#stack); existe una 0.31 en beta, que se descarta hasta que sea estable. |
| `wgpu` | `30` | `default-features = false`, `features = ["std", "parking_lot", "metal"]`. Sin `wgsl` por ahora (no hay shaders); se añade cuando se necesite. |
| `pollster` | `1` | Bloquea sobre `request_adapter` / `request_device` sin runtime async, coherente con "sin runtime async". |
| `tracing`, `tracing-subscriber` | — | Logs de arranque, tamaño y escala. |
| `anyhow` / `thiserror` | — | `thiserror` en `utrr-render` (errores tipados), `anyhow` en `utrr-app`. |

## Reparto de responsabilidades
- **`utrr-render`**: `Renderer` (instancia, superficie, dispositivo, cola y configuración).
  - `Renderer::new(window)` crea la superficie sobre `Arc<Window>` y elige un formato **no sRGB**.
  - `resize(width, height)` reconfigura solo si ambos son > 0.
  - `render(clear)` limpia con el color y presenta; reconfigura y reintenta si la superficie está `Outdated`/`Lost`, y omite el frame si está `Occluded`/`Timeout`.
  - `Rgb` y su conversión a `wgpu::Color`, con tests.
- **`utrr-app`**: `ApplicationHandler` de winit 0.30. Crea la ventana en `resumed`, delega en el renderer y gestiona `CloseRequested`, `Resized`, `ScaleFactorChanged` y `RedrawRequested`.

## Decisiones
- **Píxeles físicos**: el tamaño de la superficie siempre sale de `window.inner_size()`. En `ScaleFactorChanged` se usa el `inner_size_writer` de winit y se reconfigura con el tamaño resultante.
- **Formato no sRGB**: la superficie usa `Bgra8Unorm` si está disponible, de modo que `#1a1b26` se ve exactamente así. Más adelante los colores de las celdas se mezclan en espacio gamma, como hacen los emuladores de terminal; si se quisiera mezcla lineal, se revisará.
- **`ControlFlow::Wait`**: sin bucle continuo, para cumplir "nada se renderiza si no cambió" ([arquitectura.md](../../arquitectura.md#principios)) y no gastar CPU ni energía.
- **Asignación de memoria**: no se hacen asignaciones por frame; el único recurso por frame es la textura de la superficie. La medición de RSS decide si hace falta ajustar `desired_maximum_frame_latency` o el tamaño del backend.
- **Salida con código 0**: `event_loop.exit()` en `CloseRequested`; `main` devuelve `Ok(())`. Con `panic = "abort"` cualquier error inesperado es visible, no se silencia.

## Alternativas descartadas
- `winit` 0.31 beta: API aún inestable.
- `tokio` / `async-std` para `request_adapter`: añade memoria y complejidad; `pollster` basta.
- Redibujo continuo a 60 Hz: gasta CPU sin cambios visibles.
