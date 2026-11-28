# Spec H10.6 — Control de la integración

Historia: [incremento-10-zsh.md](../../historias/incremento-10-zsh.md#h106-control-de-la-integración)

**Estado: Verificada**

## Alcance
Hoy Bamboo inyecta su integración en toda shell cuyo ejecutable se llama `zsh` (H10.2), sin forma de evitarlo. Esta historia añade:

1. La clave `shell-integration = auto | zsh | none`: `none` no inyecta nada.
2. La variable `BAMBOO_RESOURCES`, para cargar `bamboo.zsh` a mano desde el `.zshrc` con `source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"`.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Las claves `shell` y `shell-args` | Siguen pendientes; se sigue lanzando `$SHELL -l` |
| Integración para bash y fish | No hay scripts; `auto` no inyecta nada en ellas |
| `Bamboo.app/Contents/Resources` como valor de `BAMBOO_RESOURCES` | H12 (distribución); hasta entonces es la carpeta de H10.2 |
| Cambiar la integración de shells ya abiertas al guardar la configuración | Solo afecta a las sesiones nuevas, como `working-directory` |
| Activar partes sueltas de la integración (solo `OSC 7`, solo `OSC 133`) | No se pide |

## Requisitos

**Configuración (`bamboo-config`)**
- **R1** Nueva clave `shell-integration = auto | zsh | none`, por defecto `auto`, que se aplica al guardar (afecta a las sesiones que se abran después). Cualquier otro valor es un error de configuración (H4.3) y deja el valor anterior; `shell-integration =` vuelve a `auto`. Sale de la lista de claves pendientes y aparece en `+show-config` y en la plantilla.

**Inyección (`bamboo-app`)**
- **R2** Con `auto`, se inyecta como hoy: solo si el ejecutable de la shell se llama `zsh` (H10.2 R3).
- **R3** Con `zsh`, se inyecta aunque el ejecutable tenga otro nombre (`zsh-5.9`, un enlace propio), para quien sabe que su shell es zsh (decisión 2).
- **R4** Con `none`, la shell arranca sin inyección: ni `ZDOTDIR` ni `BAMBOO_ZSH_ZDOTDIR` cambian respecto al entorno de Bamboo, y zsh carga sus archivos sin pasar por los de Bamboo.

**Carga manual (`bamboo-app`, `bamboo.zsh`)**
- **R5** Toda sesión, con cualquier valor de la clave y cualquier shell, recibe `BAMBOO_RESOURCES` exportada con la carpeta de recursos de H10.2 R2 (`$XDG_DATA_HOME/bamboo` o `~/.local/share/bamboo`), y antes de lanzarla Bamboo se asegura de que los archivos de la integración estén ahí (decisión 3). Si no puede escribirlos, no la define, anota el `warn` de H10.2 y la sesión arranca sin inyección.
- **R6** `source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"` desde el `.zshrc` de una shell sin inyección activa los mismos hooks que la inyección: `OSC 7` (sin emitir nada mientras se cargan los archivos de arranque, H10.3 R1) y `OSC 133` (H10.5).
- **R7** Cargarlo a mano en una shell que ya tiene la inyección no hace nada (H10.2 R10): cada hook queda registrado una vez y no se emite nada dos veces.
- **R8** Una zsh hija (lanzada dentro de la sesión) hereda `BAMBOO_RESOURCES`, así que la misma línea del `.zshrc` también le carga los hooks; sin esa línea, sigue sin integración (H10.2 R11).

**Documentación**
- **R9** Se actualizan `integracion-zsh.md` (modo manual, la variable, cómo comprobarlo), `configuracion.md` (la clave, `BAMBOO_RESOURCES` en el entorno), `memoria.md`, la tabla de specs y `docs/ejemplos/bamboo.conf` si hace falta.

**Memoria**
- **R10** La clave es un enum de tres valores; cada sesión recibe una variable más en su entorno. Nada crece con el uso.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La clave | R1 | Tests de `bamboo-config`: los tres valores, vacío, un valor erróneo (mensaje y valor anterior), `+show-config`, plantilla, ya no está en `PENDING` | Pasa (tests de `bamboo-config`) |
| `shell-integration = none` desactiva la inyección | R2–R4 | Tests de la decisión en `bamboo-app` (sin PTY): el entorno que se añade para `/bin/zsh`, `/opt/homebrew/bin/zsh-5.9` y `/bin/bash` con cada valor. Manual: con `none`, `echo ${BAMBOO_SHELL_INTEGRATION-sin}` da `sin` y `cmd+t` tras un `cd` hereda por el sistema (H10.3 R7); al volver a `auto`, una pestaña nueva da `1` | Pasa (tests de `session.rs`; manual del usuario en Bamboo: con `none`, sin `BAMBOO_SHELL_INTEGRATION`, `BAMBOO_RESOURCES` definida y `cmd+t` hereda el directorio) |
| `BAMBOO_RESOURCES` | R5 | Tests de `bamboo-app`: la variable con cada valor y con bash; sin ella si no se puede instalar | Pasa (tests de `session.rs`) |
| `source "$BAMBOO_RESOURCES/…/bamboo.zsh"` activa los hooks a mano | R6–R8 | Tests de `bamboo-shell` con el zsh real: sin inyección y con la línea en el `.zshrc`, `BAMBOO_SHELL_INTEGRATION=1`, se emiten `OSC 7` y `OSC 133` en cada prompt y nada durante el arranque (también con un `cd` en el `.zshrc`); con inyección y la línea, los hooks una vez y las secuencias una vez por prompt; una zsh hija con la línea tiene los hooks. Manual: con `none` y la línea en el `.zshrc` real, `cmd+t` tras un `cd` y `cmd+shift+up` funcionan | Pasa (tests de `bamboo-shell/tests/zsh.rs`; manual del usuario en Bamboo con p10k y oh-my-zsh: con `none` y la línea, `BAMBOO_SHELL_INTEGRATION=1`, `cmd+shift+up` y p10k sin avisos; con `auto` y la línea, `_bamboo_precmd` una vez) |
| Documentación | R9 | `integracion-zsh.md`, `configuracion.md`, `memoria.md`, tabla de specs | Hecho |
| Memoria | R10 | `memoria.md` | Hecho: nada crece con el uso; sin `footprint` |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **Los tres valores de `configuracion.md` (`auto | zsh | none`)**, aunque la historia solo pide `none`. `zsh` cuesta una rama más y cubre una shell zsh con otro nombre. Alternativa: solo `auto | none`, y `zsh` cuando lleguen `shell` y `shell-args`.
2. **`zsh` fuerza la inyección sin mirar el nombre**: si la shell no es zsh (bash con `shell-integration = zsh`), recibe `ZDOTDIR` y no le pasa nada, porque bash no lo lee; no se avisa.
3. **`BAMBOO_RESOURCES` en todas las sesiones y los archivos siempre instalados**, también con `none` y con bash. Con `none` hacen falta para cargar a mano, y con bash una zsh lanzada dentro también puede cargarlos. Son dos archivos pequeños que ya se escriben hoy con zsh. Alternativa: solo con zsh, lo que deja sin hooks a quien usa bash y abre zsh de vez en cuando.
4. **La documentación recomienda la línea protegida** `[[ -n $BAMBOO_RESOURCES ]] && source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"`, para que el mismo `.zshrc` funcione en otros terminales sin error. La línea sin protección de la historia sigue funcionando dentro de Bamboo.
5. **`BAMBOO_RESOURCES` es la carpeta de recursos, no la de zsh**: la ruta del CA (`$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh`) lo pide, y es la forma que tendrá `Resources` en H12.
6. **La rama sale de `main`** (`feat/shell-integration-control`).
