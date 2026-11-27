# Spec H10.2 — Inyección automática

Historia: [incremento-10-zsh.md](../../historias/incremento-10-zsh.md#h102-inyección-automática)

**Estado: Verificada**

## Alcance
Hoy Bamboo lanza `zsh -l` con el entorno heredado y unas pocas variables propias (H1.1). Esta historia hace que, cuando la shell es zsh, Bamboo cargue su propio código de integración **sin tocar el `.zshrc` del usuario**, con el truco de `ZDOTDIR` que usan Ghostty y kitty:

1. Bamboo apunta `ZDOTDIR` a una carpeta suya con un `.zshenv`.
2. Ese `.zshenv` devuelve `ZDOTDIR` a su valor original y carga el `.zshenv` del usuario.
3. zsh sigue solo con `.zprofile`, `.zshrc` y `.zlogin` del usuario, porque ya ve su `ZDOTDIR` de siempre.
4. En shells interactivas se carga además `bamboo.zsh`, donde irán los hooks.

Esta historia monta el mecanismo y lo deja probado. Los hooks que emiten `OSC 7` y `OSC 133` llegan con las historias que los usan.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Hooks en `precmd`/`preexec` y las secuencias `OSC 7`, `OSC 133` y `OSC 2` | H10.3, H10.4 y H10.5 (decisión 2) |
| La clave `shell-integration` (`none` desactiva la inyección) y `BAMBOO_RESOURCES` para cargar `bamboo.zsh` a mano | [H10.6](../../historias/incremento-10-zsh.md#h106-control-de-la-integración) |
| Las claves `shell` y `shell-args` | Siguen pendientes; se sigue lanzando `$SHELL -l` |
| bash, fish y otras shells | No se inyecta nada; se lanzan como hoy |
| Los archivos dentro de `Bamboo.app/Contents/Resources` | H12 (distribución); hasta entonces van dentro del binario (decisión 1) |
| Recargar la integración en shells ya abiertas | Solo afecta a las sesiones nuevas |

## Requisitos

**Archivos de integración (`shell-integration/zsh/`, `bamboo-shell`)**
- **R1** Los archivos de la integración viven en el repositorio en `shell-integration/zsh/` (`.zshenv` y `bamboo.zsh`) y `bamboo-shell` los incluye en el binario.
- **R2** Antes de lanzar una sesión con zsh, Bamboo se asegura de que estén en `$XDG_DATA_HOME/bamboo/shell-integration/zsh/` (o `~/.local/share/bamboo/shell-integration/zsh/` si `XDG_DATA_HOME` no está o está vacía): crea la carpeta si falta y escribe cada archivo solo si falta o su contenido es distinto, de forma atómica (temporal y `rename`). Si no puede, lo anota en el registro (`warn`) y la sesión arranca **sin inyección**, como hoy.

**Inyección (`bamboo-shell`, `bamboo-pty`, `bamboo-app`)**
- **R3** Se inyecta solo si el programa de la sesión es zsh: el nombre de su archivo es `zsh` (`/bin/zsh`, `/opt/homebrew/bin/zsh`). Con otra shell, el entorno es el de hoy.
- **R4** Al inyectar, `ZDOTDIR` apunta a la carpeta de R2. Si el entorno de Bamboo tenía `ZDOTDIR` (aunque esté vacía), su valor se pasa en `BAMBOO_ZSH_ZDOTDIR`; si no la tenía, `BAMBOO_ZSH_ZDOTDIR` no llega a la shell aunque estuviera en el entorno de Bamboo.

**El `.zshenv` de Bamboo**
- **R5** Lo primero que hace es devolver `ZDOTDIR` a su valor original (el de `BAMBOO_ZSH_ZDOTDIR`, o sin definir si no estaba) y borrar `BAMBOO_ZSH_ZDOTDIR`. Después carga el `.zshenv` del usuario de donde lo buscaría zsh (`$ZDOTDIR` si está definida, aunque esté vacía; si no, `$HOME`) si existe y se puede leer.
- **R6** Cada archivo de arranque del usuario (`.zshenv`, `.zprofile`, `.zshrc`, `.zlogin`) se carga **exactamente una vez**, en el mismo orden y desde la misma carpeta que sin Bamboo, en shells de login e interactivas, solo interactivas, solo de login y no interactivas (`zsh -c`). Si el `.zshenv` del usuario cambia `ZDOTDIR`, zsh lee los demás de la carpeta nueva, como sin Bamboo.
- **R7** Lo que esos archivos definen (variables, opciones, funciones, alias) queda igual que sin Bamboo: se cargan al nivel superior, no dentro de una función. Al terminar el arranque, `ZDOTDIR` y `BAMBOO_ZSH_ZDOTDIR` valen lo mismo que sin Bamboo.
- **R8** En shells interactivas carga `bamboo.zsh` después del `.zshenv` del usuario, también si éste termina antes con `return`. En las no interactivas no carga nada propio. (Cambiado durante la implementación, decisión 7:) si el `.zshenv` del usuario tiene un error que corta el arranque (`${x?}`, un error de sintaxis), zsh se salta todo lo que queda, también `bamboo.zsh`, igual que sin Bamboo se salta `.zprofile`, `.zshrc` y `.zlogin`.
- **R9** El `.zshenv` y `bamboo.zsh` no escriben nada en la pantalla (el *instant prompt* de powerlevel10k avisa de cualquier salida durante el arranque), no dejan variables propias salvo la de R10, y no se ven afectados por alias ni funciones con nombres de órdenes que el usuario haya definido en `/etc/zshenv`.

**`bamboo.zsh`**
- **R10** Define `BAMBOO_SHELL_INTEGRATION` (sin exportar) y no hace nada más si ya estaba definida, para que cargarlo dos veces (inyectado y a mano en H10.6) no duplique los hooks. En esta historia no registra hooks (decisión 2).

**Shells hijas**
- **R11** Una zsh lanzada dentro de la sesión (`zsh`, un script) no hereda la inyección: ve el `ZDOTDIR` original y carga los archivos del usuario de la forma normal.

**Archivos del usuario**
- **R12** Bamboo no crea, modifica ni borra ningún archivo fuera de su carpeta de R2.

**Documentación**
- **R13** Se actualizan `integracion-zsh.md` (dónde están los archivos, las variables), `arquitectura.md`, `memoria.md` y la tabla de specs.

**Memoria**
- **R14** Los archivos están en el binario como `&'static str` (unos cientos de bytes) y en disco una vez; cada sesión con zsh añade dos variables a su entorno. Nada crece con el uso.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Archivos en su carpeta | R1, R2 | Tests de `bamboo-shell`: la ruta (`XDG_DATA_HOME`, vacía, `HOME`); crear la carpeta; no reescribir si son iguales (mismo `mtime`); reescribir si cambian; error si no se puede escribir | Pasa (tests de `bamboo-shell`) |
| Solo con zsh | R3, R4 | Tests de `bamboo-shell`: el entorno que se añade con `/bin/zsh`, `/opt/homebrew/bin/zsh` y `/bin/bash`; con `ZDOTDIR` definida, vacía y sin definir; `BAMBOO_ZSH_ZDOTDIR` heredada se quita | Pasa (tests de `bamboo-shell` y `removed_variables_do_not_reach_the_program` de `bamboo-pty`) |
| La inyección usa `ZDOTDIR` y restaura el valor original | R5, R7 | Tests con el zsh real del sistema en un `HOME` temporal, con el entorno vaciado: `ZDOTDIR` sin definir, vacía y en otra carpeta; al terminar el arranque, `ZDOTDIR` y `BAMBOO_ZSH_ZDOTDIR` como sin Bamboo | Pasa (tests de `bamboo-shell/tests/zsh.rs`) |
| Los archivos del usuario se cargan una sola vez | R6, R8 | Los mismos tests: cada archivo del usuario anota su nombre en un registro; con y sin Bamboo el registro es igual, para `-l -i`, `-i`, `-l` y `-c`; `bamboo.zsh` se carga solo en las interactivas; un `.zshenv` del usuario que cambia `ZDOTDIR`, uno que termina con `return` y uno con un error | Pasa (tests de `bamboo-shell/tests/zsh.rs`) |
| Sin efectos en la shell | R7, R9, R10 | Tests: el arranque no escribe nada en la salida; las variables tras arrancar son las mismas que sin Bamboo salvo `BAMBOO_SHELL_INTEGRATION`; un alias `source` y una función `unset` en un `/etc/zshenv` simulado (`zsh -f` + `source`) no lo rompen; cargar `bamboo.zsh` dos veces | Pasa (tests de `bamboo-shell/tests/zsh.rs`; un test compara variables, funciones, opciones y entorno exportado) |
| Shells hijas | R11 | Test: una zsh lanzada desde la shell inyectada carga los archivos del usuario y no `bamboo.zsh` | Pasa (tests de `bamboo-shell/tests/zsh.rs`) |
| Bamboo no modifica ningún archivo del usuario | R12 | Tests: los archivos del `HOME` temporal no cambian (contenido y `mtime`) y no aparece ninguno nuevo fuera de la carpeta de R2. Manual: en Bamboo con la configuración real del usuario, `echo $ZDOTDIR`, `echo $BAMBOO_SHELL_INTEGRATION`, p10k sin aviso del *instant prompt*, `git status` en el directorio de la configuración del usuario sin cambios | Pasa (tests de `bamboo-shell/tests/zsh.rs`; manual del usuario en Bamboo: `ZDOTDIR` sin definir como antes, `BAMBOO_SHELL_INTEGRATION=1`, p10k sin cambios, `~/.zshenv` y `~/.zshrc` con sus fechas de antes) |
| Documentación | R13 | `integracion-zsh.md`, `arquitectura.md`, `memoria.md`, tabla de specs | Hecho |
| Memoria | R14 | `memoria.md` | Hecho: no hay nada que crezca con el uso; sin `footprint` |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **Los archivos van dentro del binario y se escriben en `$XDG_DATA_HOME/bamboo/shell-integration/zsh/`** (por defecto `~/.local/share/...`), como el estado de H9.6 va en la carpeta XDG de estado. No hay aún `Bamboo.app` con `Resources` (H12), y junto al ejecutable no hay nada en desarrollo. Alternativas descartadas: `$TMPDIR` (macOS lo limpia a los pocos días de no usarlo, aunque se reescribiría al abrir una sesión) y `~/Library/Application Support/bamboo` (el proyecto ya sigue XDG). En H12 se podrá leer de `Resources` en su lugar.
2. **Esta historia no emite secuencias**: `bamboo.zsh` solo marca que está cargado. Los hooks se añaden en H10.3 (`OSC 7`), H10.4 y H10.5 (`OSC 133`), cada uno con su test y su uso real; así esta historia se prueba aislada y no se emiten secuencias que Bamboo aún ignora.
3. **Siempre se inyecta con zsh hasta H10.6**, que añade `shell-integration = none`. La clave sigue en la lista de pendientes (se acepta y se ignora sin aviso).
4. **Variable `BAMBOO_ZSH_ZDOTDIR`** para el valor original, como `GHOSTTY_ZSH_ZDOTDIR` y `KITTY_ORIG_ZDOTDIR`. Se distingue «sin definir» de «vacía» por si existe o no.
5. **Los tests lanzan el zsh del sistema** (`/bin/zsh`, que existe en macOS y en el runner `macos-latest` de la CI). Si en otra máquina no hay zsh, se saltan con un mensaje en lugar de fallar.
6. **La rama sale de `main`** (`feat/zsh-injection`). El cambio sin confirmar de `docs/ejemplos/bamboo.conf` es tuyo y lo dejo fuera de los commits.
7. **(Durante la implementación) Un `.zshenv` del usuario con un error corta también la integración.** El diseño cargaba `bamboo.zsh` en un bloque `always` para que llegara aunque el archivo fallara. Al probarlo, zsh sin Bamboo se salta `.zprofile`, `.zshrc` y `.zlogin` tras un error así, y con `always` Bamboo los cargaba: el arranque dejaba de ser el de siempre (R6). Se quita `always`: un error corta lo que queda, como en zsh. Una configuración rota se queda sin hooks, igual que sin sus propios archivos.
