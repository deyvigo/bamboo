# Tareas H1.1

- [x] `rustix` en `[workspace.dependencies]` y `utrr-pty` (R1)
- [x] `utrr-pty`: apertura del PTY, lanzamiento como líder de sesión y tamaño inicial (R1, R2, R3)
- [x] `utrr-pty`: hilo lector con buffer fijo y callbacks (R4)
- [x] `utrr-pty`: `write_all` y `Drop` sin zombis (R5, R9)
- [x] `utrr-input`: `Key`, `Modifiers`, `encode` con tests unitarios (R6)
- [x] Tests de integración de `utrr-pty`: login, eco, backspace, ctrl+c, Unicode, sin zombis (R1–R5, R9)
- [x] `utrr-app`: `UserEvent`, conversión de teclas, IME, volcado `UTRR_DUMP_PTY` (R7, R8, R10)
- [ ] Verificación manual con `UTRR_DUMP_PTY=1` (R7, R8)
- [x] Medir RSS con una sesión (31 MB); el registro definitivo en `memoria.md` se hace al cerrar H1.4
- [ ] fmt, clippy, test y CI en verde (todos)
