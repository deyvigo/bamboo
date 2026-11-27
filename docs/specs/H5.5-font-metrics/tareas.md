# Tareas H5.5

- [x] Aprobar las decisiones de la spec

**A. Configuración (`bamboo-config`)**
- [x] `Config`, las cuatro claves, la plantilla, `+show-config` y quitarlas de `PENDING`, con tests (R1, R2, R3)

**B. Métricas (`bamboo-font`, `bamboo-render`, `bamboo-app`)**
- [x] `bamboo-font`: celda ajustada y desplazamiento del glifo, con tests (R4, R5, R10)
- [x] `bamboo-render`: `set_font_metrics`; tests con la GPU de líneas, pares anchos y cursor con otra celda (R6)
- [x] `bamboo-app`: `Settings`, `Changes` y filas y columnas del terminal y del PTY, con tests (R7, R12)
- [x] Documentación de la fase B
- [x] Comprobación manual de la fase B (con `scripts/boxes.sh` y `line-height` 1.4)

**C. Pesos (`bamboo-font`, `bamboo-render`, `bamboo-app`)**
- [x] `bamboo-font`: todas las caras, elección por peso y eje `wght`, con tests con Menlo y `SFNSMono` (R8, R9)
- [x] `bamboo-font`: respaldos con los mismos pesos, con tests (R11)
- [x] `bamboo-render` y `bamboo-app`: `set_font_weights` y cambio en caliente, con tests (R12)
- [x] Documentación de la fase C (R14)
- [x] `footprint` con `line-height` 1.5 (R13)
- [x] Comprobación manual de los pesos

**Cierre**
- [x] fmt, clippy, test y CI en verde de cada fase
