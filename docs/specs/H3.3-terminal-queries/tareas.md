# Tareas H3.3

- [x] `utrr-term`: cola de respuestas acotada, `take_replies`, `set_default_colors` y `set_cell_pixels` (R1, R9, R10, R12)
- [x] `utrr-term`: DA1, DA2 y XTVERSION con tests (R2–R4, R8)
- [x] `utrr-term`: DSR (`5n`, `6n`) con tests (R5)
- [x] `utrr-term`: `CSI 14/16/18/19 t` con tests (R6)
- [x] `utrr-term`: `osc_dispatch` con `OSC 10` y `OSC 11` y tests (R7)
- [x] Actualizar el test de secuencias no soportadas, que usa `CSI 6 n` (R5)
- [x] `utrr-app`: vaciar la cola y escribirla al PTY en cada `Output`, y dar a `Terminal` los colores y el tamaño de la celda (R10, R11)
- [x] `scripts/queries.sh` (escrito) y comprobación manual en la ventana real (R2–R7, R11)
- [x] `utrr-term`: paradas de tabulación (`HTS`, `TBC`, `CHT`, `CBT`, `HT`), con tests (R15)
- [x] `utrr-term` y `utrr-render`: pantalla invertida `?5`, con tests (R16)
- [x] `utrr-term`: juegos de caracteres G0 y G1, `SO` y `SI`, gráficos de DEC y `ESC 7`/`ESC 8`, con tests (R17)
- [x] `utrr-term` y `utrr-input`: LNM (`CSI 20 h`/`l`), con tests (R18)
- [x] `vttest`, menús 1, 2 y 6, con las desviaciones anotadas en el diseño
- [x] Comprobar el `footprint` en reposo (R9)
- [ ] fmt, clippy, test y CI en verde (todos), también en `fix/vttest-deviations`
