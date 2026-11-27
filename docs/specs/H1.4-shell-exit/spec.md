# Spec H1.4 — Cierre de sesión

Historia: [incremento-01-shell.md](../../historias/incremento-01-shell.md#h14-cierre-de-sesión)

## Alcance
Cuando la shell termina (`exit`, `Ctrl+D`, una señal o un fallo), la ventana se cierra y la aplicación termina. Cuando el usuario cierra la ventana con la shell viva, la shell y lo que lanzó terminan limpiamente. En ningún caso quedan procesos huérfanos ni zombis.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Comportamiento de cierre de macOS (la X cierra la ventana pero la app sigue en el Dock) | H12.5 |
| Mantener la ventana abierta si la shell falla al arrancar, o confirmar el cierre si hay un proceso en primer plano | Configuración (incremento 4) |
| Cierre de una sola pestaña o panel con varias sesiones | Incremento 8 |
| Mostrar el código de salida en la interfaz | Más adelante |

## Requisitos
- **R1** Al terminar el proceso hijo, la aplicación cierra la ventana y sale con código 0. El código de salida de la shell se registra en el log (`warn` si es distinto de 0 o si murió por una señal).
- **R2** El fin de la shell se detecta esperando al proceso hijo (`wait`), no esperando al cierre del terminal. Así, un proceso en segundo plano que mantiene abierto el terminal no impide cerrar la ventana.
- **R3** `Pty::spawn` llama a `on_exit` una sola vez, después de recoger (`wait`) al hijo, desde un hilo propio que bloquea sin consumir CPU. La firma pasa a `on_exit(Option<ExitStatus>)`: recibe el estado, o `None` si falló la espera.
- **R4** Cuando se descarta el `Pty` con la shell viva (por ejemplo, al cerrar la ventana), se envía `SIGHUP` al grupo de procesos de la shell y se espera hasta 500 ms a que termine; si no, se envía `SIGKILL` a su grupo y al proceso. Siempre se recoge al hijo.
- **R5** Al descartar el `Pty`, también se envía `SIGKILL` a lo que quede en el grupo de procesos de la shell (la shell ya había terminado, pero dejó algo en su grupo).
- **R6** Sin huérfanos: tras cerrar, no queda ningún proceso iniciado por la shell, con la shell en reposo, con un comando en primer plano y con un trabajo en segundo plano.
- **R7** Cerrar es rápido (≲ 1 s en el peor caso) y no añade espera activa: no hay *polling*.
- **R8** El hilo de espera usa una pila pequeña (64 KB) y el consumo de memoria con una sesión sigue ≤ 35 MB.

## Límites conocidos
- **Carrera de zsh**: si el cierre llega en los primeros milisegundos tras terminar un comando, zsh puede salir al recibir `SIGHUP` sin enviarlo a sus trabajos en segundo plano, que quedarían huérfanos. Es un comportamiento interno de zsh (se mide: con ≥ 2 ms de reposo nunca ocurre) y un usuario no puede cerrar la ventana tan deprisa. Los tests cierran tras un reposo de 300 ms.
- **Sin recorrer la tabla de procesos**: solo se limpia lo que la shell reenvía y lo que queda en el grupo de la shell. Un proceso que cambia de sesión (por ejemplo, un demonio lanzado con `setsid`) no es un trabajo de la shell y no se toca, como en cualquier terminal.
- **`Cmd+Q` y señales**: pueden terminar el proceso sin ejecutar `Drop`; ver el diseño.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El proceso hijo termina limpiamente | R3 | Test de `bamboo-pty`: `on_exit` se llama una sola vez, con el estado de salida correcto (código 0, código distinto de 0 y señal) | Pasa (tests de `bamboo-pty`: código 0, código 3, señal 9 y `on_exit` una sola vez) |
| La ventana se cierra al salir de la shell | R1 | Prueba con la aplicación real: una shell de prueba que escribe y sale hace que `bamboo` termine solo con código 0 en pocos segundos. Manual: `exit` y `Ctrl+D` en la ventana | Pasa (aplicación real con shells de prueba: sale sola con código 0 en 0,3–0,6 s; confirmado por el usuario con `exit` y `Ctrl+D` en la ventana) |
| Un proceso en segundo plano no impide el cierre | R2 | Test de `bamboo-pty`: `sh -c 'sleep 30 & exit'` notifica el fin de la shell sin esperar a `sleep` | Pasa (test: el fin se notifica sin esperar a `sleep 30`; con la aplicación real, también) |
| No quedan procesos huérfanos al cerrar la ventana | R4, R6 | Tests de `bamboo-pty`: tras descartar el `Pty`, no existen ni la shell ni un comando en primer plano (`sleep`) ni un trabajo en segundo plano de zsh interactivo | Pasa (tests de `bamboo-pty` y prueba de `SIGTERM` con la aplicación real; el usuario comprobó que no queda nada al cerrar con `sleep 300 &`, con un comando en primer plano y con `Cmd+Q`) |
| Una shell que ignora `SIGHUP` también termina | R4 | Test de `bamboo-pty`: `trap '' HUP` y espera; tras descartar, el proceso no existe y el descarte tarda < 2 s | Pasa (test con `trap '' HUP`: se mata y el descarte tarda < 3 s) |
| No quedan procesos en el grupo de la shell | R5 | Test de `bamboo-pty`: tras `sh -c 'sleep 30 & exit'` y descartar, `sleep` ya no existe | Pasa (test y prueba con la aplicación real: no queda `sleep` tras salir la shell) |
| Sin zombis | R3, R4 | Los tests anteriores comprueban `kill(pid, 0)` = `ESRCH` | Pasa (los tests comprueban que los procesos desaparecen) |
| Sin espera activa y memoria | R7, R8 | `footprint` y CPU en reposo con la aplicación abierta (≤ 35 MB, 0,0 %), registrado en [memoria.md](../../memoria.md) | Pasa (31 MB de *footprint*, CPU en reposo 0,0 %; el hilo de espera bloquea en `wait`, sin *polling*) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (131 tests en local y CI en verde) |
