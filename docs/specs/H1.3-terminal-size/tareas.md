# Tareas H1.3

- [x] `bamboo-render`: `grid_dimensions` con tests (R1)
- [x] `bamboo-term`: `Grid::resize` y `Terminal::resize` con tests (R2)
- [x] `bamboo-pty`: `Pty::resize` y tests de integración con `stty size`, `tput` y `SIGWINCH` (R4)
- [x] `bamboo-render`: `GridRenderer::resize_grid` y `Renderer::resize_grid`, con test de dibujado fuera de pantalla (R3)
- [x] `bamboo-app`: rejilla dinámica al arrancar, en `Resized` y en `ScaleFactorChanged`, solo si cambia (R5, R7)
- [x] `bamboo-app`: tamaño mínimo de ventana (R6)
- [x] Verificación manual: `tput cols; tput lines`, línea de `x`, arrastrar bordes, mínimo (R1, R5, R6)
- [x] Medir RSS con la ventana por defecto (26–31 MB) y maximizada (82–88 MB), y registrarlo en `memoria.md` (R8)
- [ ] fmt, clippy, test y CI en verde (todos)
