# Memoria

uTrr tiene como requisito transversal usar poca RAM. Este documento fija el presupuesto, las técnicas y el registro de mediciones.

## Presupuesto

Medido como RSS en macOS con `footprint`:

| Escenario | Objetivo |
|---|---|
| Arranque, 1 ventana, 1 pestaña, historial vacío | ≤ 40 MB |
| Cada pestaña adicional inactiva, historial vacío | ≤ 2 MB |
| 10 000 líneas × 200 columnas de historial | ≤ 8 MB por sesión |
| Abrir y cerrar 100 pestañas | RSS final = inicial ±5 % |

Una regresión de RSS superior al 10 % falla la integración continua.

## Técnicas por componente

| Componente | Técnica |
|---|---|
| Celdas | `Cell` de **8 bytes**: `char` (4 B) + índice de estilo `u16` + flags `u16`. Los estilos (colores, subrayado) se internan en una tabla por sesión y no se guardan en cada celda. |
| Hipervínculos y grafemas compuestos | Tabla lateral indexada; solo ocupa memoria si se usan. |
| Historial (scrollback) | Ring buffer que **crece bajo demanda** (no se reserva `scrollback-lines` al inicio). Los blancos finales de cada fila no se guardan. Los bloques antiguos se comprimen con LZ4 y se descomprimen al hacer scroll hasta ellos. Tope explícito con `scrollback-limit`. |
| Pantalla alternativa | Se asigna al entrar en el modo y se libera al salir. |
| Atlas de glifos | Empieza pequeño y crece por páginas; LRU; atlas de color solo si hay emoji; sin copia en RAM tras subirlo a la GPU. |
| Fuentes | Archivos mapeados con `mmap` en lugar de leídos a memoria; fuentes de fallback cargadas de forma perezosa; un único `FontCache` compartido por todas las pestañas. |
| Caché de shaping | Acotada por número de entradas (LRU). |
| Pestañas inactivas | Sin buffers de render ni instancias GPU; solo conservan su grid. Los buffers de instancias se reutilizan entre frames. |
| Lectura del PTY | Buffer fijo reutilizable de 64 KB por sesión; sin asignaciones nuevas por lectura. |
| Hilos | Un hilo lector por PTY con pila de 256 KB; sin runtime async. |
| Asignador | Comparar `mimalloc` con el del sistema usando `utrr-bench`; elegir el de menor huella sostenida. |
| Binario | `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, `opt-level = 3`; features mínimas de `wgpu` (solo Metal en macOS). |

## Cómo medir

- `dhat`: perfil de asignaciones en los tests del grid y del historial.
- `cargo bloat`: tamaño del binario por crate y función.
- Instruments (Allocations / Leaks) en macOS.
- `footprint <pid>`: RSS del proceso en ejecución.
- `utrr-bench`: abre N pestañas, vuelca M líneas, cierra todo y reporta el RSS en cada fase.

## Registro de RSS por incremento

Se completa al cerrar cada incremento.

| Incremento | Escenario | Objetivo | Medido |
|---|---|---|---|
| 0 | Ventana vacía | ≤ 25 MB | — |
| 1 | 1 sesión | ≤ 35 MB | — |
| 3 | `vim` abierto y cerrado | vuelve al nivel previo | — |
| 5 | Con ligaduras, Nerd Font y emoji | ≤ 40 MB | — |
| 6 | 10 000 líneas × 200 col | ≤ 8 MB de historial | — |
| 8 | 100 pestañas abiertas y cerradas | ±5 % del inicial | — |
| 12 | 50 pestañas en `uTrr.app` | presupuesto completo | — |
