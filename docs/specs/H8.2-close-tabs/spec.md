# Spec H8.2 — Cerrar pestañas

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h82-cerrar-pestañas)

**Estado: Verificada**

## Alcance
La acción `close_tab` (por defecto `cmd+w`) cierra la pestaña activa. Si en ella hay un programa en primer plano distinto de la shell (`vim`, `cargo run`, `sleep`), un diálogo pide confirmación antes. Al cerrar la última pestaña se cierra la ventana.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Botón de cerrar en cada pestaña (`tab-show-close-button`) y cerrar con el clic central | [H8.8](../../historias/incremento-08-pestanas.md#h88-estilo-de-la-barra) |
| Confirmar al cerrar la ventana (botón rojo) o al salir con programas en marcha | [H12.5](../../historias/incremento-12-release.md#h125-comportamiento-de-ventana-en-macos) |
| Una clave para no confirmar nunca | No se hace |
| Contar los trabajos en segundo plano (`sleep 100 &`) como «en ejecución» | No se hace (decisión 2) |
| Reabrir la pestaña cerrada | No se hace |

## Requisitos
**Acción y atajo (`bamboo-input`)**
- **R1** `Action::CloseTab`, con el nombre `close_tab` y la descripción «Closes the active tab, asking first if a program is running». Sale de `LATER_ACTIONS` y entra en `ACTIONS` justo después de `new_tab`. No admite argumento ni es de `main_screen_only`. Atajo por defecto `cmd+w` (`ctrl+shift+w` en Linux). Se redefine, se desactiva y puede acabar una secuencia como cualquier otra acción.

**Proceso en primer plano (`bamboo-pty`)**
- **R2** `Pty::foreground_process() -> Option<ForegroundProcess>`: el grupo de procesos en primer plano del terminal (`tcgetpgrp` sobre el maestro) cuando **no es el de la shell**. `None` si la shell está en primer plano, si ya terminó o si la consulta falla. `ForegroundProcess` lleva el `pid` del líder del grupo y su nombre si se puede saber (`proc_name` en macOS, `/proc/<pid>/comm` en Linux).

**Aplicación (`bamboo-app`)**
- **R3** `close_tab` sobre la pestaña activa: sin programa en primer plano se cierra sin preguntar. Con uno, un diálogo del sistema pregunta «Close this tab?» con el detalle «“vim” is still running in it and will be ended.» (o «A program is still running…» si no hay nombre) y los botones **Close** y **Cancel**; *Cancel* (o `escape`) no cambia nada. El diálogo bloquea, como el de pegar ([H6.2](../H6.2-selection-clipboard/spec.md)). Antes de preguntar, la secuencia de atajos pendiente ya terminó con la acción.
- **R4** **Cerrar** quita la pestaña y suelta su sesión: la shell recibe `SIGHUP` en su grupo, como al cerrar la ventana hoy ([H1.4](../H1.4-shell-exit/spec.md)). Se activa la pestaña de la derecha o, si no hay, la de la izquierda, con lo que hace activar ([H8.1](../H8.1-open-tabs/spec.md) R12). El aviso de que esa shell terminó, que llega después, se ignora.
- **R5** Al cerrar **la última** pestaña se cierra la ventana y termina la aplicación, como cuando sale la última shell.

**Memoria y documentación**
- **R6** Cerrar una pestaña libera su `Terminal` (historial incluido), su PTY y sus hilos; no queda nada en la ventana. Se mide con `footprint`: abrir 20 pestañas con `cmd+t`, cerrarlas con `cmd+w` y comparar con el inicial (objetivo ±5 %, [memoria.md](../../memoria.md)).
- **R7** Se actualizan `atajos.md` (`cmd+w`), `interfaz.md`, `memoria.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `close_tab` cierra la pestaña activa | R1, R4 | Tests de `bamboo-input`: `cmd+w` y `ctrl+shift+w`, el nombre se lee y se lista. Tests de `bamboo-config`: la línea ya no se ignora. Manual: tres pestañas, `cmd+w` en la del medio activa la de la derecha; en la última activa la de la izquierda; `keybind = cmd+w=unbind` | Cumplido |
| Si hay un proceso distinto de la shell, se pide confirmación | R2, R3 | Tests de `bamboo-pty`: con la shell en su prompt no hay proceso; con `sleep` en marcha sí, con su pid y el nombre `sleep`; tras acabar vuelve a no haberlo. Manual: `cmd+w` con `vim` abierto pregunta y *Cancel* lo deja; *Close* cierra; con `sleep 100 &` no pregunta | Cumplido |
| Al cerrar la última pestaña se cierra la ventana | R5 | Manual: `cmd+w` en la única pestaña cierra la ventana y la aplicación | Cumplido |
| Memoria | R6 | Manual: `footprint` con 1 pestaña, tras abrir 20 y tras cerrarlas; `heap`, hilos y `leaks` en tres ciclos. La lectura baja de `footprint` queda en +13,5 %, excepción explicada en `memoria.md` (el heap vivo no crece por ciclo) | Cumplido |
| Documentación | R7 | `atajos.md`, `interfaz.md`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **Diálogo del sistema** (`NSAlert`), como el de pegar: no hace falta interfaz propia y el usuario reconoce el aviso. Bloquea el bucle mientras está abierto; la salida de las shells se acumula y se dibuja al cerrarlo.
2. **Solo cuenta el primer plano.** Se pregunta si el grupo en primer plano del terminal no es la shell, que es lo que el usuario ve en marcha y lo que `tcgetpgrp` da en una llamada. Un trabajo en segundo plano no pregunta, aunque el `SIGHUP` también lo termine (como en Terminal.app con su configuración por defecto). Recorrer los hijos de la shell necesitaría otra API por sistema.
3. **Sin clave para desactivar la confirmación**: la historia no la pide y se puede añadir después sin cambiar nada de esto.
4. **Cerrar no espera a la shell más de lo que ya espera la ventana**: soltar el `Pty` manda `SIGHUP` y espera hasta 500 ms a una shell que lo ignore (luego `SIGKILL`). Con shells normales es inmediato.
5. **La rama sale de `main`** (`feat/close-tabs`).
