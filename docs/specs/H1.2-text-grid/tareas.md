# Tareas H1.2

- [x] Dependencias: `vte`, `swash`, `memmap2`, `wgpu/wgsl` (R3, R6, R9)
- [x] `utrr-term`: `Cell` y `Grid` con tests (R1, R2)
- [x] `utrr-term`: `Terminal` + `vte::Perform` con tests de secuencias de zsh (R3, R4, R11)
- [x] `utrr-term`: *damage* por fila con tests (R5)
- [x] `utrr-font`: carga con `mmap`, métricas de celda y rasterizado con tests (R6, R7)
- [x] `utrr-render`: atlas con tests de asignación (R8)
- [x] `utrr-render`: pipeline, *shader* e instancias persistentes (R9, R10, R11, R12)
- [x] `utrr-app`: hilo lector → `Terminal` compartido → redibujado agrupado, retirar `UTRR_DUMP_PTY` (R15, R16)
- [x] `utrr-app`: tamaño de ventana según la rejilla, margen y cambio de escala (R13, R14)
- [x] Verificación manual en la ventana real: texto, cursor y ajuste de la ventana a factor 2.0 (R9, R11, R13). La prueba con otro factor de escala sigue pendiente, como en H0.2
- [x] Medir RSS (26–31 MB); el registro definitivo en `memoria.md` se hace al cerrar H1.4 (R17)
- [x] fmt, clippy, test y CI en verde (todos)
