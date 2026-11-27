# Spec H10.3 — Directorio heredado

Historia: [incremento-10-zsh.md](../../historias/incremento-10-zsh.md#h103-directorio-heredado)

**Estado: Verificada**

## Alcance
Hoy cada pestaña y cada ventana de la barra lateral abren su shell en el directorio desde el que se lanzó Bamboo (`/` si se abre desde el Finder). Esta historia hace que las pestañas nuevas abran en el directorio de la pestaña activa, y que las ventanas nuevas de la barra lateral empiecen como la primera sesión al abrir Bamboo:

1. La integración de zsh (H10.2) emite `OSC 7` con el directorio actual: su primer hook.
2. `Terminal` lee `OSC 7` y guarda el último directorio que le dijeron.
3. Al abrir una pestaña, Bamboo lanza la shell en ese directorio, según la nueva clave `working-directory` (`inherit`, `home` o una ruta).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Mostrar el directorio en la barra lateral desde `OSC 7` (hoy sale del sistema) | [H10.4](../../historias/incremento-10-zsh.md#h104-estado-en-la-barra-lateral) |
| `OSC 133` y los hooks de prompt y comando | H10.4 y H10.5 |
| `shell-integration = none` y cargar `bamboo.zsh` a mano | H10.6 |
| Restaurar los directorios al reabrir Bamboo | H12 (`window-save-state`) |
| Directorios remotos (`OSC 7` desde `ssh`): abrir una sesión en otra máquina | No se hace: se ignoran (R4) |
| `kitty-shell-cwd://` y otras formas que no son `file://` | Más adelante, si algún programa las usa |
| `OSC 7` emitido por bash o fish | No se inyecta nada en ellas; heredan por el sistema (R7) |
| Paneles | Incremento 13 |

## Requisitos

**Emitir el directorio (`shell-integration/zsh/bamboo.zsh`)**
- **R1** En shells interactivas, `bamboo.zsh` emite `OSC 7 ; file://<host><ruta> ST` antes de cada prompt (`precmd`) y, desde el primer prompt, cada vez que cambia el directorio (`chpwd`), así que un `cd` dentro de un comando largo también llega. Mientras se cargan los archivos de arranque no emite nada, aunque hagan `cd`. `<host>` es `$HOST`; `<ruta>` es `$PWD` con cada byte fuera de `A-Z a-z 0-9 / . _ ~ -` escrito como `%XX` (UTF-8, `;` y espacios incluidos).
- **R2** Los hooks se añaden a `precmd_functions` y `chpwd_functions` (sin `add-zsh-hook`, que dejaría una función más en la shell del usuario) y no escriben nada visible. Cargar `bamboo.zsh` dos veces no los duplica (H10.2 R10).

**Leer el directorio (`bamboo-term`)**
- **R3** `Terminal` interpreta `OSC 7 ; file://<host>/<ruta>`, con BEL o ST: decodifica los `%XX` de la ruta y guarda `host` y ruta como el directorio actual (`current_directory()`). Los `;` sin codificar dentro de la ruta se conservan. Una ruta que no es absoluta, que no es `file://`, con un `%` mal formado o de más de 4096 bytes se ignora y deja el directorio anterior. `ESC c` no lo borra: es de la shell, no de la pantalla. Ya no se registra como no soportado (H10.1 R10).
- **R4** El directorio solo cuenta como local si `host` está vacío, es `localhost` o coincide (sin distinguir mayúsculas) con el nombre de la máquina. Un directorio remoto no se hereda.

**Heredar (`bamboo-config`, `bamboo-app`)**
- **R5** Nueva clave `working-directory = inherit | home | <ruta>`, por defecto `inherit`, que se aplica al guardar (afecta a las sesiones que se abran después). `<ruta>` es absoluta o empieza por `~/` (o es `~`); cualquier otro valor es un error de configuración (H4.3) y deja el valor anterior. Sale de la lista de claves pendientes.
- **R6** Al abrir una pestaña (atajo, botón `+`), la shell nueva empieza en:
  - `inherit`: el directorio de la pestaña activa (la de la ventana que se está mostrando).
  - `home`: `$HOME`.
  - `<ruta>`: esa carpeta, con `~` expandida.
- **R7** El directorio de la pestaña activa para `inherit` es, por orden: el último `OSC 7` local de su terminal; si no hay, el directorio de su shell según el sistema (para bash, fish o zsh sin integración); si tampoco, `$HOME`.
- **R8** La primera sesión al abrir Bamboo y la de cada ventana nueva de la barra lateral no heredan de ninguna pestaña (decisión 5): con `inherit`, empiezan en el directorio de Bamboo si no es `/` (lanzado desde un terminal, como en desarrollo) y en `$HOME` si lo es (desde el Finder o el Dock) (decisión 3). Con `home` o una ruta, como las pestañas (R6).
- **R9** Si el directorio elegido no existe o no es una carpeta (se borró, la ruta de la configuración está mal), la shell empieza en `$HOME` y se anota un `warn`; si `$HOME` tampoco vale, en el directorio de Bamboo. Abrir la pestaña nunca falla por el directorio.

**Documentación**
- **R10** Se actualizan `integracion-zsh.md` (la secuencia y qué la emite), `configuracion.md` (la clave), `memoria.md` y la tabla de specs; en el diseño de H10.1 la fila de `OSC 7` pasa a «añadida en H10.3».

**Memoria**
- **R11** Cada terminal guarda como mucho un directorio (`String` del host y `PathBuf` de hasta 4096 bytes), que se sustituye y no crece. La clave es un enum con una ruta.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| zsh emite `OSC 7` | R1, R2 | Tests de `bamboo-shell` con el zsh real: tras `cd` a una carpeta con espacios, `;`, `%` y acentos, la salida trae la secuencia con la ruta codificada; decodificada da `$PWD`; `bamboo.zsh` dos veces registra cada hook una vez; sin integración no se emite | Pasa (tests de `bamboo-shell/tests/zsh.rs`, también que un `cd` en el `.zshrc` no emite nada) |
| `Terminal` lee `OSC 7` | R3 | Tests de `bamboo-term`: BEL y ST, host vacío y con nombre, `%XX` (UTF-8, `%3B`), `;` sin codificar, ruta relativa, otro esquema, `%` mal formado, más de 4096 bytes, `ESC c`; no se registra como no soportado | Pasa (tests de `bamboo-term`) |
| Local o remoto | R4 | Tests de la decisión (sin winit): vacío, `localhost`, el nombre de la máquina en mayúsculas, otra máquina | Pasa (tests de `directory.rs`; `hostname()` comparado con el `$HOST` de zsh en `bamboo-pty`) |
| Se usa OSC 7 con `working-directory = inherit` | R5–R9 | Tests de `bamboo-config` (valores, `~`, errores, `+show-config`) y de la elección del directorio (sin winit): `inherit` con `OSC 7`, sin él, remoto, sin nada; `home`; ruta; carpeta borrada; primera sesión y ventana nueva desde `/` y desde otra carpeta. Manual: `cd` a una carpeta y `cmd+t` abre allí; una ventana nueva de la barra lateral no, abre en `$HOME` (Bamboo abierto desde el Finder) o en la carpeta desde la que se lanzó; con un programa largo tras un `cd` también; `ssh` a otra máquina y `cmd+t` abre en el directorio local de antes | Pasa (tests de `bamboo-config`, `directory.rs` y `bamboo-pty`; manual del usuario en Bamboo: primera pestaña, `cmd+t` tras `cd` y durante un comando, ventana nueva, `home`, carpeta inexistente, `ssh` y p10k sin avisos) |
| Documentación | R10 | `integracion-zsh.md`, `configuracion.md`, `memoria.md`, diseño de H10.1, tabla de specs | Hecho |
| Memoria | R11 | `memoria.md` | Hecho: un directorio por terminal, que se sustituye; sin `footprint` |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **Si no hay `OSC 7`, se hereda el directorio que da el sistema** (el que ya se usa para el título, H8.4), y solo después `$HOME`. Así bash, fish o una zsh sin integración también heredan. La historia pide `OSC 7`, que manda cuando está. Alternativa: solo `OSC 7`, y `$HOME` sin él.
2. **Emitir en `precmd` y en `chpwd`**: `chpwd` cubre un `cd` dentro de un comando que aún no ha terminado; `precmd` vuelve a decirlo tras cada comando por si otro programa emitió un `OSC 7` distinto (oh-my-zsh lo hace en algunos terminales). Son unos 50 bytes por prompt.
3. **La primera sesión, con `inherit`**: el directorio de Bamboo si no es `/` (lanzado desde un terminal, como con `cargo run`) y `$HOME` si es `/` (desde el Finder o el Dock), como hace Ghostty. Alternativa: siempre `$HOME`, que cambia el arranque en desarrollo.
4. **El nombre de la máquina se lee con `uname`** (`rustix`, que ya es dependencia de `bamboo-pty`, con la función `system`) una vez al arrancar.
5. **Las ventanas nuevas de la barra lateral no heredan** (cambiado por el usuario): empiezan como la primera sesión al abrir Bamboo (R8). Una ventana es un espacio de trabajo nuevo, no una continuación de la pestaña activa.
6. **La rama sale de `main`** (`feat/inherit-directory`).
