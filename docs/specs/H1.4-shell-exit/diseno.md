# Diseño H1.4

## Problema de partida
En H1.1, `on_exit` se llamaba cuando el hilo lector veía EOF en el maestro, es decir, cuando **todos** los que tenían abierto el esclavo lo habían cerrado. Eso falla en dos casos:
- Un proceso en segundo plano que hereda el terminal (`sleep 100 &`) lo mantiene abierto aunque la shell haya terminado: la ventana no se cerraría.
- `Drop` hacía `kill` (SIGKILL) solo al proceso de la shell. Una shell interactiva que muere por SIGKILL no avisa a sus trabajos, que se quedan huérfanos.

## Detección del fin: un hilo que espera al hijo
`Pty::spawn` mueve el `Child` a un hilo `bamboo-pty-waiter` que llama a `child.wait()` (bloquea en el kernel, sin CPU). Al volver:
1. Marca el estado compartido como terminado y despierta con una `Condvar` a quien espere (el `Drop`).
2. Llama a `on_exit(status)`; el estado es `None` solo si `wait` falla (por ejemplo, `ECHILD`).

El hilo lector deja de llamar a `on_exit`: solo alimenta datos y termina al ver EOF o un error. `Pty` guarda el pid (como `rustix::process::Pid`), el maestro y el estado compartido, pero ya no el `Child`.

Se descarta el *polling* con `try_wait` por el consumo de CPU en reposo (R7). Se descarta también un manejador de `SIGCHLD`: es global al proceso y habría que gestionar varias sesiones con él en el incremento 8.

## Orden de los eventos y de la salida
`on_exit` puede llegar antes de que el hilo lector entregue los últimos bytes. No importa: la aplicación cierra la ventana al recibirlo. La consecuencia es que, si la shell escribe un error y sale al instante, la ventana desaparece sin dejarlo ver. Queda registrado el código de salida; una opción para mantener la ventana abierta llega con la configuración.

## `Drop`: terminar con cortesía y luego a la fuerza
```
si la shell sigue viva:
    killpg(pid, SIGHUP)               ← la shell reenvía SIGHUP a sus trabajos y sale
    esperar hasta 500 ms a que el hilo de espera la recoja
    si sigue viva:
        killpg(pid, SIGKILL); kill(pid, SIGKILL)
        esperar hasta 1 s
killpg(pid, SIGKILL), ignorando ESRCH  ← lo que haya quedado en el grupo de la shell
```
- La shell es líder de sesión y de su grupo (`setsid`), así que su `pgid` es su `pid`. Una shell interactiva pone cada trabajo en su propio grupo, por eso hace falta que **ella** reciba `SIGHUP` y lo reenvíe: matar solo su grupo dejaría los trabajos huérfanos. Zsh lo hace por defecto (opción `HUP`).
- El maestro se cierra después, al terminar `Drop`. El kernel envía entonces `SIGHUP` al grupo en primer plano del terminal, que es una red de seguridad más.
- **Reutilización de pid**: el último `killpg` se ejecuta tras recoger al hijo. POSIX no reasigna un pid mientras exista un grupo con ese id, y si el grupo está vacío la llamada falla con `ESRCH`. Queda el caso teórico de que el pid se reasigne a otro líder de grupo en el intervalo entre la salida de la shell y el descarte (normalmente milisegundos, porque la aplicación cierra al instante).
- El tiempo de espera (500 ms) bloquea el hilo principal solo si la shell no responde a `SIGHUP`. En el caso normal termina en pocos milisegundos.

## Aplicación
- `UserEvent::ShellExited(Option<ExitStatus>)`: la aplicación registra el estado (`info` si es 0, `warn` si no) y llama a `event_loop.exit()`.
- `main` ya devuelve el control tras `run_app`, así que `App` y el `Pty` se descartan con normalidad y se ejecuta la secuencia de `Drop`.
- `CloseRequested` ya llamaba a `event_loop.exit()`; no cambia.

## Qué se midió y qué se descartó
- **Limpieza de trabajos**: con el `Drop` anterior (solo `SIGKILL` al proceso de la shell) fallan los dos tests de limpieza; con el nuevo pasan. Se comprobó con una mutación del código en cada cambio de los tests.
- **Cerrar el maestro antes de señalar (hangup del kernel)**: se probó haciendo que el hilo lector sondee con `poll` sobre el maestro y una tubería de aviso, para poder soltar su copia del descriptor y cerrar el terminal. Con el mismo reposo previo al cierre, el resultado fue idéntico al de solo señales (15/15 desde 2 ms en ambos), y la zsh interactiva falla igual si se cierra en el instante exacto del prompt. No aporta nada medible, añade dos funciones de `rustix` y una tubería, y se descartó.
- **Orden de la salida y del aviso de fin**: `on_exit` puede adelantarse a los últimos bytes de salida, así que los tests esperan primero a la salida. También esperan al prompt antes de teclear en un `sh` interactivo, porque lo tecleado antes de que arranque se pierde (fallaba una de cada ~150 ejecuciones, y más bajo carga).
- **Estabilidad**: los tests de `bamboo-pty` pasan 200/200 sin carga y 80/80 con 8 bucles de CPU ocupando la máquina.

## `Cmd+Q` y señales
`Cmd+Q` y las señales (`SIGTERM`) pueden terminar el proceso sin ejecutar los destructores, de modo que la secuencia de `Drop` no corre. Aun así el kernel cierra el maestro y envía `SIGHUP` al grupo en primer plano; una zsh interactiva, al recibirlo, lo reenvía a sus trabajos. Se comprueba con una prueba de la aplicación real (ver la spec). El comportamiento de cierre propio de macOS llega en H12.5.

## Alternativas descartadas
- **Mantener `on_exit` por EOF y añadir un temporizador**: sigue sin detectar el fin real de la shell y añade un plazo arbitrario.
- **`Drop` con solo `SIGKILL`**: deja trabajos huérfanos (ver arriba).
- **Matar a todos los procesos de la sesión por `sid`**: macOS no ofrece una llamada para ello sin recorrer la tabla de procesos.

## Memoria
Un hilo más con 64 KB de pila. El objetivo del incremento 1 sigue siendo ≤ 35 MB; se mide y se registra en `memoria.md` al terminar.
