# Spec H1.1 — Shell en un PTY

Historia: [incremento-01-shell.md](../../historias/incremento-01-shell.md#h11-shell-en-un-pty)

## Alcance
Al abrir Bamboo se lanza zsh como shell de login dentro de un PTY. Las teclas de la ventana se traducen a bytes y llegan al PTY. La salida de la shell se lee en un hilo dedicado.

## Fuera de alcance
- Mostrar la salida en la ventana: rejilla y glifos llegan en H1.2. Mientras tanto la salida se puede volcar a la terminal desde la que se lanza Bamboo (R8).
- Redimensionar el PTY (`TIOCSWINSZ` al cambiar la ventana): H1.3. Aquí el tamaño es fijo, 80×24.
- Cerrar la ventana cuando la shell termina con `exit`, y la limpieza ordenada de procesos: H1.4. Aquí solo se evita dejar un zombi al cerrar la ventana (R9).
- Modo de cursor de aplicación (DECCKM), ratón, pegado con corchetes y teclas Inicio/Fin/Supr/RePág: incrementos 3 y 6.
- Tecla Option como Alt (escritura de `ESC` + tecla): se decidirá con la configuración.

## Requisitos
- **R1** `bamboo-pty` abre un par maestro/esclavo con `rustix`, lanza el programa como líder de sesión con el esclavo como terminal de control y como entrada, salida y error estándar.
- **R2** La shell por defecto es `$SHELL` o `/bin/zsh`, con el argumento `-l` (shell de login).
- **R3** El entorno del hijo define `TERM=xterm-256color`, `COLORTERM=truecolor`, `TERM_PROGRAM=bamboo`, `TERM_PROGRAM_VERSION=<versión>` y `LANG=en_US.UTF-8` solo si no hay `LANG`.
- **R4** Un hilo lector con pila de 256 KB y un único buffer de 64 KB reutilizado entrega los bytes leídos a un callback como `&[u8]`, sin asignar por lectura. Al terminar la lectura (EOF o `EIO`) invoca una sola vez el callback de salida.
- **R5** `Pty::write_all` escribe todos los bytes en el maestro, reintentando ante escrituras parciales e interrupciones.
- **R6** `bamboo-input` traduce teclas a bytes con una función pura, sin depender de winit:
  - texto → su UTF-8;
  - `Enter` → `\r`; `Tab` → `\t`; `Shift+Tab` → `ESC [ Z`; `Escape` → `0x1b`;
  - `Backspace` → `0x7f`; con `Cmd` → `0x15` (`Ctrl+U`, borra hasta el inicio de la línea); con `Ctrl` → `0x17` (`Ctrl+W`, borra la palabra anterior); con `Option` → `ESC 0x7f` (zsh: `backward-kill-word`). Prioridad: `Cmd` > `Ctrl` > `Option`;
  - flechas → `ESC [ A/B/C/D`, y con modificadores `ESC [ 1 ; m X` con `m = 1 + shift(1) + alt(2) + ctrl(4)`; excepciones habituales de macOS: `Cmd+←` → `0x01` (inicio de línea), `Cmd+→` → `0x05` (fin de línea), `Option+←` → `ESC b` y `Option+→` → `ESC f` (palabra anterior y siguiente);
  - `Ctrl` + letra → `0x01`…`0x1a`; `Ctrl+Espacio` → `0x00`; `Ctrl+[` → `0x1b`;
  - cualquier otra combinación con `Cmd` no genera bytes (se reserva para atajos).
- **R7** `bamboo-app` lanza la shell al crear la ventana, convierte los eventos de teclado de winit al tipo de `bamboo-input` y escribe el resultado en el PTY. También acepta texto confirmado por el IME (`Ime::Commit`).
- **R8** Con `BAMBOO_DUMP_PTY=1`, la salida de la shell se copia sin modificar a stdout. Sin la variable se descarta. Es una ayuda temporal, se retira en H1.2.
- **R9** Al soltar el `Pty` (cerrar la ventana) se cierra el maestro, se termina el proceso hijo y se recoge su estado: no queda un zombi.
- **R10** Cuando la shell termina, la aplicación lo registra en el log (`shell exited`) y sigue abierta; cerrar la ventana al salir es H1.4.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| zsh arranca como shell de login | R1–R3 | Test de integración en `bamboo-pty`: lanza `zsh -l -f`, ejecuta `[[ -o login ]] && echo LOGIN_$((6*7))` y espera `LOGIN_42` | Pasa (test `zsh_starts_as_a_login_shell`; además `ps` muestra el hijo real como `/bin/zsh -l`) |
| Teclas imprimibles, `enter`, `backspace`, flechas y `ctrl+c` llegan al PTY y funcionan | R5–R7 | Tests unitarios de `bamboo-input` para cada tecla; tests de integración: eco de texto, `backspace` borra un carácter, `ctrl+c` interrumpe `sleep` y la shell sigue respondiendo | Pasa (tests automáticos y prueba manual del usuario: `ls`, `echo`, `cd`, flechas, `ctrl+c`, `backspace` y sus combinaciones con `cmd`, `ctrl` y `option`) |
| Acentos y Unicode llegan correctamente | R6, R7 | Test de integración: `cat` devuelve `áéñ€日本` byte a byte; manual con `BAMBOO_DUMP_PTY=1`, tecleando acentos con tecla muerta (`Option+e`, `e`) | Pasa (test `unicode_text_round_trips` y prueba manual del usuario) |
| Se ve la sesión de forma manual | R8 | Manual: `BAMBOO_DUMP_PTY=1 cargo run`, escribir `ls`, `echo hola`, `cd /tmp` y flechas en la ventana de Bamboo y ver la salida en la terminal. Al escribir `exit`, el log muestra `shell exited` y la ventana sigue abierta (R10) | Pasa (prueba manual del usuario con `BAMBOO_DUMP_PTY=1`; la salida de zsh llega al volcado) |
| Sin zombis al cerrar la ventana | R9 | Test: tras soltar el `Pty`, el PID del hijo ya no existe (`kill(pid, 0)` devuelve `ESRCH`) | Pasa (test `dropping_the_pty_reaps_the_child`; tras terminar Bamboo no queda ningún `zsh -l`) |
| Control de memoria | — | `footprint` con la sesión en reposo, registrado en [memoria.md](../../memoria.md). Objetivo del incremento: ≤ 35 MB | Pasa (provisional): 31 MB con una sesión en reposo; la cifra definitiva se registra al cerrar H1.4 |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (30 tests en local; CI en verde en la rama y el PR #2 está mergeado) |
