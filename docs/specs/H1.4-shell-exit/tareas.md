# Tareas H1.4

- [x] `bamboo-pty`: hilo de espera, estado compartido y `on_exit(ExitStatus)` (R2, R3, R8)
- [x] `bamboo-pty`: `Drop` con `SIGHUP`, plazo, `SIGKILL` y limpieza del grupo (R4, R5, R7)
- [x] `bamboo-pty`: tests de integración (estado de salida, segundo plano, huérfanos, `trap '' HUP`, zombis) (R3–R6)
- [x] `bamboo-app`: cerrar la aplicación al recibir `ShellExited` y registrar el estado (R1)
- [x] Prueba con la aplicación real: shell de prueba que sale, y `SIGTERM` con un trabajo en segundo plano (R1, R6)
- [x] Verificación manual: `exit`, `Ctrl+D`, cerrar la ventana con un comando en marcha (R1, R4, R6)
- [x] Medir RSS y CPU en reposo y registrarlo en `memoria.md` (R7, R8)
- [x] fmt, clippy, test y CI en verde (todos)
