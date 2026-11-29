# Integración con zsh

Objetivo: que zsh se comporte exactamente igual que siempre (plugins, temas, prompts complejos) y que además comparta con Bamboo información útil como el directorio actual y el resultado de cada comando.

## Entorno

Bamboo lanza `zsh -l` (shell de login) y define:

| Variable | Valor |
|---|---|
| `TERM` | `xterm-256color` (o `bamboo` si el terminfo propio está instalado en `~/.terminfo`) |
| `COLORTERM` | `truecolor` |
| `TERM_PROGRAM` | `bamboo` |
| `TERM_PROGRAM_VERSION` | versión de Bamboo |
| `LANG` | el heredado; `en_US.UTF-8` si no hay ninguno |
| `BAMBOO_RESOURCES` | la carpeta de recursos de Bamboo (`$XDG_DATA_HOME/bamboo` o `~/.local/share/bamboo`), con cualquier shell y cualquier valor de `shell-integration`; no se define si Bamboo no puede escribir allí ([H10.6](specs/H10.6-shell-integration-control/spec.md)) |

## Compatibilidad necesaria para los plugins

- Truecolor y 256 colores.
- Subrayado rizado y con color (resaltado de sintaxis).
- Bracketed paste.
- Cambio de forma del cursor (DECSCUSR) para el modo vi.
- Pantalla alternativa y reporte de foco.
- Anchos correctos de caracteres Unicode, emoji e iconos Nerd Font.
- Respuestas a consultas de dispositivo (DA1, DA2, XTVERSION) y de color (OSC 10/11), usadas por temas que detectan fondo claro u oscuro.
- Salida sincronizada (`CSI ? 2026 h` … `l`): mientras dura, Bamboo no dibuja el contenido del terminal, así que un prompt que se redibuja no parpadea. Si un programa no la cierra, a 1 s se dibuja igualmente.
- Consulta de modos (DECRQM, `CSI ? Ps $ p`), con la que los programas averiguan, por ejemplo, si existe la salida sincronizada.

Plugins y temas contemplados: oh-my-zsh, zinit, powerlevel10k (incluido *instant prompt*), zsh-autosuggestions, zsh-syntax-highlighting, fzf-tab, modo vi.

### Cómo probarlos

`scripts/zsh-plugins.sh omz` y `scripts/zsh-plugins.sh zinit` abren zsh, dentro de Bamboo, con todos esos plugins en un entorno aislado en `$TMPDIR/bamboo-zsh-plugins/`: ni se leen ni se tocan `~/.zshrc`, `~/.p10k.zsh` ni `~/.cache`. Los plugins se clonan la primera vez; `scripts/zsh-plugins.sh clean` lo borra todo. fzf-tab necesita `fzf` instalado.

Para ver qué secuencias ignora Bamboo, se arranca con `BAMBOO_LOG=bamboo_term::unsupported=debug`: cada una se registra en forma legible (`CSI ? 2027 h`, `OSC 4 ?`), sin el texto de los `OSC`.

## Inyección no intrusiva

Con `shell-integration = auto` (por defecto), cuando la shell es zsh (el nombre de su ejecutable es `zsh`), Bamboo carga su integración sin tocar los archivos del usuario ([H10.2](specs/H10.2-zsh-injection/spec.md)):

1. Escribe, antes de cada sesión y con cualquier shell, los archivos de `shell-integration/zsh/` (`.zshenv` y `bamboo.zsh`, incluidos en el binario) en `$XDG_DATA_HOME/bamboo/shell-integration/zsh/`, o en `~/.local/share/bamboo/shell-integration/zsh/` si `XDG_DATA_HOME` no está. Solo los reescribe si faltan o han cambiado. Si no puede, zsh arranca sin integración y queda un aviso en el registro.
2. Si el usuario tenía `ZDOTDIR`, guarda su valor en `BAMBOO_ZSH_ZDOTDIR` (aunque esté vacía), y apunta `ZDOTDIR` a esa carpeta.
3. zsh lee el `.zshenv` de Bamboo, que devuelve `ZDOTDIR` a su valor (o la quita si no estaba), borra `BAMBOO_ZSH_ZDOTDIR` y carga el `.zshenv` del usuario. En shells interactivas carga después `bamboo.zsh`, que define `BAMBOO_SHELL_INTEGRATION` (sin exportar) y, más adelante, los hooks.
4. zsh sigue por su cuenta con `.zprofile`, `.zshrc` y `.zlogin` del `ZDOTDIR` del usuario. Cada archivo se carga **intacto, una sola vez y en el orden de siempre**, y las zsh que se lancen dentro ya no ven la inyección. Bamboo nunca modifica los archivos del usuario.

Un error en el `.zshenv` del usuario que corta el arranque (`${x?}`, un error de sintaxis) corta también la integración, igual que zsh se salta los demás archivos.

Para comprobarlo dentro de Bamboo:

```zsh
echo ${ZDOTDIR-sin definir}           # el valor de siempre
echo $BAMBOO_SHELL_INTEGRATION       # 1
```

## Hooks y secuencias emitidas

`bamboo.zsh` añade sus funciones a `precmd_functions`, `preexec_functions` y `chpwd_functions` (sin `add-zsh-hook`). Hoy emite:

- `OSC 7 ; file://$HOST<ruta> ST` antes de cada prompt y, desde el primero, en cada `cd`. La ruta va codificada byte a byte (`%20`, `%3B`, `%C3%B1`). Mientras se cargan los archivos de arranque no emite nada, para que el *instant prompt* de p10k no avise ([H10.3](specs/H10.3-inherit-directory/spec.md)).
- `OSC 133;A ST` al empezar cada prompt, en `precmd`. Zsh ya ha pintado el `%` de `PROMPT_SP` y está al principio de la fila del prompt, así que `PS1` no se toca ([H10.5](specs/H10.5-prompt-navigation/spec.md)).
- `OSC 133;C ST` al empezar la salida de cada comando, en `preexec`.

Bamboo marca con ellas las filas, para `jump_to_prompt` y `select_command_output` ([atajos.md](atajos.md#prompts)). `OSC 133;B` y `OSC 133;D` no se emiten; si llegan de otro programa se aceptan sin hacer nada.

Bamboo guarda el último directorio local de cada terminal; un `OSC 7` de otra máquina (`ssh`) no se hereda. Las secuencias de integración de shell que conoce Bamboo:

| Secuencia | Significado |
|---|---|
| `OSC 133;A` | Inicio del prompt |
| `OSC 133;B` | Fin del prompt (comienza la entrada del comando) |
| `OSC 133;C` | Inicio de la salida del comando |
| `OSC 133;D;<código>` | Fin del comando con su código de salida |
| `OSC 7` | Directorio actual |
| `OSC 2` | Título (comando en ejecución) |

## Qué habilita

- Nuevas pestañas y ventanas abren en el directorio actual (`working-directory = inherit`).
- Saltar entre prompts (`jump_to_prompt`) y seleccionar la salida de un comando (`select_command_output`).
- La barra lateral muestra directorio, comando en ejecución y si el último terminó con error.
- Aviso al cerrar una pestaña con un proceso en ejecución.
- Notificación cuando termina un comando largo en segundo plano.

## Modo manual

`shell-integration` decide si se inyecta ([H10.6](specs/H10.6-shell-integration-control/spec.md)):

| Valor | Se inyecta |
|---|---|
| `auto` | Si el ejecutable de la shell se llama `zsh` |
| `zsh` | Siempre, aunque el ejecutable se llame de otra forma (`zsh-5.9`, un enlace propio) |
| `none` | Nunca: `ZDOTDIR` llega como estaba y zsh arranca como fuera de Bamboo |

El cambio se aplica al guardar, a las sesiones que se abran después.

Con `none`, los hooks se pueden cargar a mano añadiendo al `.zshrc`:

```zsh
[[ -n $BAMBOO_RESOURCES ]] && source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"
```

La comprobación de `BAMBOO_RESOURCES` hace que el mismo `.zshrc` no dé error en otros terminales; dentro de Bamboo basta con `source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"`. Cargado así, `bamboo.zsh` hace lo mismo que inyectado: `OSC 7` y `OSC 133` desde el primer prompt, sin escribir nada mientras se cargan los archivos de arranque.

- Si la shell ya tiene la inyección, la línea no hace nada: `bamboo.zsh` sale si `BAMBOO_SHELL_INTEGRATION` está definida, así que los hooks no se duplican.
- `BAMBOO_RESOURCES` está exportada, así que una zsh lanzada dentro de la sesión también carga los hooks con esa línea.
