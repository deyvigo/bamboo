# Tareas H6.1

- [x] Aprobar las decisiones de la spec
- [x] `scripts/scroll.sh` para probar a mano el desplazamiento

**A. Historial y vista (`bamboo-term`)**
- [x] `History`, su tope y el recorte de las celdas del final, con tests (R1 a R3)
- [x] Guardar las filas que salen en `scroll_region_up`, en el cambio de tamaño y vaciar con `CSI 3 J` y `ESC c`, con tests (R1, R4, R5)
- [x] `display_offset`, `view_cell`, las cuatro acciones y seguir o quedarse, con tests (R6 a R8, R10, R11)
- [x] Test de `dhat` del historial (R16)

**B. Configuración**
- [x] `scrollback-lines` en `bamboo-config` y `Settings`, en caliente, con tests (R3)

**C. Renderer**
- [x] `bamboo-render`: leer la vista con `view_cell` y ocultar el cursor, con tests con la GPU (R15)

**D. Entrada (`bamboo-input`, `bamboo-app`)**
- [x] `ScrollAction` y `scroll_key`, con tests (R13, R14)
- [x] La rueda mueve la vista en `pointer.rs`, con tests (R12)
- [x] `handle_key`: atajos y volver al final al teclear (R9, R13)

**Cierre**
- [x] Documentación (`configuracion.md`, `atajos.md`) (R17)
- [x] `footprint` (R16)
- [x] Comprobación manual con `scripts/scroll.sh`
- [x] fmt, clippy, test y CI en verde de cada fase
