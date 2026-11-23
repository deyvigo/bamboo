# Tareas H2.2

- [x] `utrr-term`: `CursorShape`, estado de forma y parpadeo y DECSCUSR con tests (R1–R4)
- [x] `utrr-render`: bits de forma en la instancia, color del cursor en los uniformes y franjas y contorno en el *shader* (R5–R8)
- [x] `utrr-render`: estado de cursor (foco y fase) y subida de una sola celda (R9, R12)
- [x] `utrr-render`: tests de píxeles de las tres formas, el hueco y el parpadeo sin reconstruir filas (R5–R9, R12)
- [x] `utrr-app`: reloj de parpadeo puro con tests de instantes sintéticos (R10, R11)
- [x] `utrr-app`: `WaitUntil`, `Focused` y reinicio con teclas y salida (R10, R11)
- [x] `scripts/cursor.sh` (las seis formas con pausas)
- [ ] Verificación manual en la ventana real: formas, parpadeo, reinicio al teclear y cursor hueco al cambiar de ventana (R2, R5–R7, R10)
- [ ] Medir CPU en reposo y RSS con el cursor parpadeando; registrar en `memoria.md` (R13). **Medido: 109 MB y ≈ 0,37 % de CPU con el parpadeo activo (frente a 30 MB y 0 % sin él); hay que reducirlo, ver abajo**
- [ ] fmt, clippy, test y CI en verde (todos)

## Pendiente tras las primeras mediciones
- [ ] Actualizar la spec y el diseño: el cursor en un segundo `draw` sin escrituras por parpadeo (R8, R9, R12) y parpadeo que se detiene tras 10 s sin actividad (R10, R13). Medido: una `queue.write_buffer` por frame cuesta ~36 MB y presentar frames periódicos ~42 MB; detener el parpadeo devuelve la memoria a ~30 MB
- [ ] Implementar y repetir la medición
