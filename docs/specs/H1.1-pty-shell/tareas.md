# Tareas H1.1

- [x] `rustix` en `[workspace.dependencies]` y `bamboo-pty` (R1)
- [x] `bamboo-pty`: apertura del PTY, lanzamiento como líder de sesión y tamaño inicial (R1, R2, R3)
- [x] `bamboo-pty`: hilo lector con buffer fijo y callbacks (R4)
- [x] `bamboo-pty`: `write_all` y `Drop` sin zombis (R5, R9)
- [x] `bamboo-input`: `Key`, `Modifiers`, `encode` con tests unitarios (R6)
- [x] Tests de integración de `bamboo-pty`: login, eco, backspace, ctrl+c, Unicode, sin zombis (R1–R5, R9)
- [x] `bamboo-app`: `UserEvent`, conversión de teclas, IME, volcado `BAMBOO_DUMP_PTY` (R7, R8, R10)
- [x] Verificación manual con `BAMBOO_DUMP_PTY=1` (R7, R8)
- [x] Medir RSS con una sesión (31 MB); el registro definitivo en `memoria.md` se hace al cerrar H1.4
- [x] fmt, clippy, test y CI en verde (todos)
