# Tareas H0.2

- [x] Añadir `[workspace.dependencies]` (winit, wgpu, pollster, tracing…) (R1, R8)
- [x] `bamboo-render`: `Rgb` + conversión a `wgpu::Color` con tests (R6, R8)
- [x] `bamboo-render`: `Renderer::new`, `resize`, `render` (R1–R6, R8)
- [x] Función que acota el tamaño de superficie, con tests (R4)
- [x] `bamboo-app`: `ApplicationHandler`, ventana y eventos (R2, R3, R5, R7)
- [x] Logs de backend, tamaño físico y escala (R1, R2, R3)
- [x] Verificación manual: Retina, arrastre, cambio de resolución, redimensión, minimizar/restaurar y cierre con código 0 sin `WARN` ni `ERROR` (R2–R5, R7)
- [x] Medir RSS y registrarlo en `memoria.md` (R9)
- [x] Probar el cambio de factor de escala entre dos pantallas distintas (R3); el log debe mostrar `scale factor changed` con el valor nuevo y `surface configured` con el tamaño físico nuevo
- [x] fmt, clippy, test y CI en verde (todos)
