# Tareas H3.1

- [x] `bamboo-term`: `Cell::PROTECTED` y estado nuevo de `Terminal` (región, DECAWM, DECOM, `SavedCursor`, DECSCA), con `ESC c` y `resize` (R1, R3, R14)
- [x] `bamboo-term`: DECSTBM con tests (R2)
- [x] `bamboo-term`: desplazamiento por la región en `line_feed`, `reverse_index`, `IL`, `DL`, `SU` y `SD` con tests, incluida la columna 0 y el daño por filas (R4–R6, R13)
- [x] `bamboo-term`: márgenes en `CUU`, `CUD`, `CNL` y `CPL` (R7)
- [x] `bamboo-term`: DECAWM y DECOM con tests (R8, R9)
- [x] `bamboo-term`: `ESC 7`/`ESC 8` y `CSI s`/`CSI u` con el estado completo (R10)
- [x] `bamboo-term`: DECSCA, DECSED y DECSEL con tests (R11, R12)
- [x] Actualizar los tests anteriores que cambian por la columna 0 de `IL`/`DL` (R5). No hizo falta: ninguno dependía de ella
- [x] `scripts/regions.sh` y comprobación manual en la ventana real (R2, R4–R9)
- [x] Comprobar el `footprint` en reposo y el test de `dhat` (R14)
- [x] Corregir la historia H3.1 y la spec de H2.2 respecto a la forma del cursor (decisión 1)
- [x] fmt, clippy, test y CI en verde (todos)
