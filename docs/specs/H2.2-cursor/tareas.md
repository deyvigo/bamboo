# Tareas H2.2

- [x] `bamboo-term`: `CursorShape`, estado de forma y parpadeo y DECSCUSR con tests (R1–R4)
- [x] `bamboo-render`: bits de forma en la instancia, color del cursor en los uniformes y franjas y contorno en el *shader* (R5–R8)
- [x] `bamboo-render`: estado de cursor (foco y fase) y subida de una sola celda (R9, R12)
- [x] `bamboo-render`: tests de píxeles de las tres formas, el hueco y el parpadeo sin reconstruir filas (R5–R9, R12)
- [x] `bamboo-app`: reloj de parpadeo puro con tests de instantes sintéticos (R10, R11)
- [x] `bamboo-app`: `WaitUntil`, `Focused` y reinicio con teclas y salida (R10, R11)
- [x] `scripts/cursor.sh` (las seis formas con pausas)
- [x] Verificación manual en la ventana real: formas, parpadeo, reinicio al teclear y cursor hueco al cambiar de ventana (R2, R5–R7, R10)
- [x] Medir CPU en reposo y RSS con el cursor parpadeando; registrar en `memoria.md` (R13). Primera versión: 109 MB y ≈ 0,37 %; versión final: 74–75 MB parpadeando con foco (excepción aceptada) y ≈ 30 MB sin foco
- [x] fmt, clippy, test y CI en verde (todos)
- [x] Actualizar la spec y el diseño: el cursor en un segundo `draw` sin escrituras (R8, R9, R12)
- [x] Implementar el segundo `draw` y repetir la medición
- [x] Decisión del usuario: sin plazo de inactividad, el cursor parpadea siempre (R10, R13); la aplicación pasa `None`; el mecanismo del plazo se conserva en el reloj para el `.conf`
