# Spec H8.4 — Títulos

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h84-títulos)

**Estado: Verificada**

## Alcance
Cada pestaña muestra un título útil en lugar del nombre de la shell ([H8.1](../H8.1-open-tabs/spec.md) R9), como en Ghostty: en el prompt, el que forma `tab-title-format` (defecto `{process} · {cwd}`, que ahí es solo el directorio); con un programa en marcha, el título que este pone con OSC 0/2 (con oh-my-zsh, la línea de órdenes entera) o, si no pone ninguno, el formato con su nombre. El título se actualiza solo cuando cambia.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Nombre manual de la pestaña (`rename_tab`, doble clic) | [H8.5](../../historias/incremento-08-pestanas.md#h85-renombrar-y-reordenar) |
| El directorio por OSC 7 (integración de zsh) | [Incremento 10](../../historias/incremento-10-zsh.md): aquí se pregunta al sistema |
| Poner el título de la pestaña activa en el de la ventana | No se hace: el título de la ventana sigue diciendo los errores de la configuración |
| Recortar `{cwd}` por la izquierda o abreviar directorios intermedios | No se hace (decisión 3) |
| La pila de títulos (`CSI 22/23 t`) | No se hace: se ignora |

## Requisitos
**Título del programa (`bamboo-term`)**
- **R1** `OSC 2 ; texto` pone el título de la ventana, `OSC 1 ; texto` el nombre del icono y `OSC 0 ; texto` los dos (con `BEL` o `ST`, como xterm); un texto vacío lo quita. Los `;` del texto son parte de él, el texto se lee como UTF-8 (lo inválido como `�`), se quitan los caracteres de control y se guardan como mucho 256 caracteres. `ESC c` (reinicio completo) quita los dos. `Terminal::title()`, `icon_name()` y `tab_title()`: el título o, si no hay, el nombre del icono (decisión 6).

**Proceso y directorio (`bamboo-pty`)**
- **R2** `Pty::foreground() -> Option<ProcessInfo>`: el líder del grupo en primer plano del terminal (la shell cuando espera en su prompt) con su `pid`, su nombre y su **directorio de trabajo** (`proc_pidinfo` con `PROC_PIDVNODEPATHINFO` en macOS, `/proc/<pid>/cwd` en Linux), cada uno `None` si el sistema no lo dice. `None` si la shell terminó o la consulta falla. `foreground_process` (H8.2) sigue igual.

**Formato (`bamboo-ui` y `bamboo-config`)**
- **R3** `TitleFormat::parse(texto)`: un texto con variables `{process}`, `{cwd}`, `{title}` e `{index}`. Una `{palabra}` que no es una de ellas hace el valor inválido; cualquier otro `{` o `}` es texto. `expand(vars)` sustituye cada variable: `{process}` el nombre del programa en primer plano (**vacío con la shell en su prompt**), `{cwd}` su directorio con el inicio (`$HOME`) escrito `~`, `{title}` el título OSC (`tab_title()` de R1, vacío si no hay) e `{index}` la posición de la pestaña desde 1. Los blancos y separadores (`·`, `•`, `|`, `-`, `–`, `—`, `:`, `,`) del **texto del formato** que quedan en los extremos se quitan, no los de los valores: `{process} · {cwd}` en el prompt es `~/dev/Bamboo`. Si queda vacío, se usa `{process}`, y si tampoco hay, el nombre de la shell.
- **R4** `tab-title-format` (defecto `{process} · {cwd}`, recarga en caliente, sale de `PENDING`). Un valor con una variable desconocida avisa como las demás claves y deja el defecto. `+show-config` lo escribe tal cual y la plantilla trae el defecto.

**Aplicación (`bamboo-app`)**
- **R5** **Qué título se ve** (decisión 1, aprobada por el usuario): en el **primer prompt** de la pestaña, antes de que llegue a la shell un fin de línea (`enter`, o un pegado con saltos), el título OSC de la shell si hay (`deyvigo@Macbook-Air:~`), como Ghostty; en los prompts siguientes, el formato. Con otro programa en primer plano, si el formato no lleva `{title}` y hay un título OSC (`tab_title()` de R1) **distinto del que había la última vez que se vio el prompt**, ese título; si no, el formato. Así no se ve en el prompt el título que pone la shell (`usuario@máquina:~`), y tampoco se usa para el comando siguiente el que dejó un programa al salir (vim). La regla es `ProgramTitle` en `bamboo-ui`.
- **R6** **Cuándo se calcula**: al abrir la pestaña, al cambiar el número de pestañas o su orden (cambia `{index}`), al recargar la configuración y **después de la salida** de la sesión: cada vez que una sesión escribe, su título se vuelve a calcular 100 ms después de la primera salida de esa ráfaga (así se ve un `sleep` que empieza tras el eco del `enter`, aunque no escriba nada). Sin salida no hay temporizador ni consultas. Con el título igual, el renderer no recibe nada (H8.1 R7).
- **R7** Las pestañas en segundo plano también actualizan su título.

**Documentación**
- **R8** Se actualizan `configuracion.md` (`tab-title-format` ya se aplica, las variables y la prioridad del OSC), `interfaz.md`, `docs/ejemplos/bamboo.conf`, `memoria.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El título sigue `tab-title-format` | R2 a R4, R6, R7 | Tests de `TitleFormat`: variables, desconocida, llaves sueltas, `~`, vacío. Tests de `bamboo-config`: la clave (defecto, inválida, `+show-config`, plantilla, fuera de `PENDING`). Tests de `bamboo-pty`: con la shell en el prompt da la shell y su directorio; tras `cd /tmp` el directorio cambia; con `sleep` da `sleep`. Manual: `vim`, `cargo run` y `cd` se ven en la pestaña; `tab-title-format = {index}: {process}` al guardar; una pestaña en segundo plano con `sleep 2; cd /tmp` cambia sola | Cumplido |
| Se actualiza con OSC 0/2 | R1, R5 | Tests de `bamboo-term`: OSC 0 y 2 con `BEL` y `ST`, `;` dentro, vacío, control, longitud, UTF-8 inválido, OSC 1 frente a OSC 2, `ESC c`. Tests de la regla de R5. Manual: con oh-my-zsh, una pestaña nueva muestra `usuario@máquina:~` y tras el primer comando (`cd`) la ruta; `caffeinate -d` y `sleep 3` se ven enteros; `printf '\e]0;hola\a'; sleep 3` muestra «hola» mientras dura; con `tab-title-format = {title} ({process})` | Cumplido |
| Documentación | R8 | `configuracion.md`, `interfaz.md`, `bamboo.conf`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **Como Ghostty: en el prompt el formato, con un programa su título** (aprobada por el usuario al verificar, en lugar de «el OSC manda siempre salvo `{title}`»). Con oh-my-zsh, que pone `usuario@máquina:~` en cada prompt, la pestaña llenaba con el usuario y la máquina; Ghostty muestra la ruta porque su integración con la shell pone ella misma el título. Bamboo lo consigue sin integración, sabiendo si la shell está en primer plano. Quien quiera el título de la shell también en el prompt lo escribe con `{title}`. Como en Ghostty, el primer prompt de una pestaña sí muestra el título de la shell (el usuario lo pidió al verificar): Bamboo sabe que se ha entrado una orden porque escribe en la shell el fin de línea.
2. **Comprobar el proceso tras la salida, no con un sondeo periódico**: lo que cambia el primer plano siempre va precedido de salida (el eco del `enter`, el prompt al volver). Una pestaña en reposo no hace nada.
3. **`{cwd}` es la ruta con `~`** (aprobada por el usuario), como en el ejemplo de `interfaz.md`; lo que no cabe se corta por el final con `…`.
4. **El proceso y el directorio son los del primer plano**: con `vim` abierto se ve `vim` y su directorio; en el prompt, la shell.
5. **La rama sale de `main`** (`feat/tab-titles`).
6. **El título (OSC 2) antes que el nombre del icono (OSC 1)**: oh-my-zsh pone en el título la línea de órdenes entera (`caffeinate -d`) y en el nombre del icono solo el comando (`caffeinate`); el usuario quiere la línea entera, cortada con `…` donde no quepa. Se probó antes lo contrario (como iTerm2) y se descartó al verificar.
7. **En el prompt, `{process}` está vacío y el formato por defecto es solo el directorio** (aprobada por el usuario): el nombre de la shell no dice nada. Quitar los separadores del formato en los extremos evita una clave nueva o un segundo formato para el prompt.
