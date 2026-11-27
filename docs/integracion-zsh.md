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

Para ver qué secuencias ignora Bamboo, se arranca con `RUST_LOG=bamboo_term::unsupported=debug`: cada una se registra en forma legible (`CSI ? 2027 h`, `OSC 4 ?`), sin el texto de los `OSC`.

## Inyección no intrusiva

Con `shell-integration = auto` o `zsh`:

1. Bamboo guarda el valor real de `ZDOTDIR` del usuario en una variable propia.
2. Apunta `ZDOTDIR` a `shell-integration/zsh/`.
3. El `.zshenv` de ese directorio restaura el `ZDOTDIR` original, carga los archivos del usuario y registra los hooks.
4. El `.zshrc` y los plugins del usuario se cargan **intactos y una sola vez**. Bamboo nunca modifica los archivos del usuario.

## Hooks y secuencias emitidas

Se registran en `precmd` y `preexec`:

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
- Saltar entre prompts (`jump_to_prompt`) y seleccionar la salida del último comando.
- La barra lateral muestra directorio, comando en ejecución y si el último terminó con error.
- Aviso al cerrar una pestaña con un proceso en ejecución.
- Notificación cuando termina un comando largo en segundo plano.

## Modo manual

Con `shell-integration = none`, la inyección se desactiva. Para activar solo los hooks, añadir al `.zshrc`:

```zsh
source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"
```
