# Atajos de teclado

## Sintaxis

```
keybind = <modificadores>+<tecla>=<acción>[:argumento]
```

- **Modificadores**: `cmd` / `super`, `ctrl` / `control`, `alt` / `opt` / `option`, `shift`. No se pueden repetir. En el `.conf`, `cmd` es siempre la tecla del sistema (⌘ o Super), también en Linux: allí se escribe `ctrl+shift+c`.
- **Teclas**: una letra, un dígito o un signo suelto (`,` `.` `/` `[` `]` `;` `'` `` ` `` `\` `-`); `enter` (`return`), `tab`, `backspace`, `escape` (`esc`), `space`, `up`, `down`, `left`, `right`, `home`, `end`, `insert`, `delete`, `pageup`, `pagedown`, `f1`…`f12`. Los signos `+` y `=` se escriben `plus` y `equal`, porque la sintaxis los usa; también valen `minus`, `comma`, `period`, `slash`, `backslash`, `semicolon`, `quote`, `grave`, `bracket_left` y `bracket_right`. No distingue mayúsculas y la tecla es la que se pulsa sin `shift`: `cmd+shift+,` es la tecla `,` con `shift`. Los modificadores deben coincidir exactamente.
- **Secuencias tipo leader**: `keybind = ctrl+a>c=copy` (pulsar `ctrl+a`, después `c`). Cada paso se escribe como un atajo (con sus modificadores) y se unen con `>`; puede haber tantos como quieras (`ctrl+a>b>c`). Ver [Secuencias](#secuencias).
- **Redefinir uno**: `keybind = cmd+j=copy` pone `copy` en `cmd+j`; si esa combinación ya tenía una acción (por defecto o tuya), la sustituye.
- **Desactivar uno**: `keybind = cmd+k=unbind`. La tecla vuelve a llegar al programa como si no hubiera atajo.
- **Quitar todos**: `keybind = clear` quita todos los atajos por defecto **y los que escribiste antes**; lo que escribas después se aplica sobre la tabla vacía. `keybind =` (sin valor) borra tus líneas y vuelven los de por defecto.
- Las líneas se aplican **en orden**, también a través de `include`, y valen al guardar el archivo (recarga en caliente) y con `reload_config`.
- **Argumentos**: `goto_tab:3`, `send_text:\x1b[A`, `resize_sidebar:+20`, `move_sidebar:left`.
- **Enviar texto**: `keybind = cmd+g=send_text:git status\n` escribe ese texto en el shell. Ver [Enviar texto](#enviar-texto).

Los errores y los conflictos se avisan como el resto de la configuración (en el título de la ventana y en el log), en la línea del archivo, y el resto de líneas se aplica:

```
keybind = cmd+foo=copy     →  `keybind`: unknown key `foo` in `cmd+foo=copy`
keybind = cmd+j=copi       →  `keybind`: unknown action `copi`; did you mean `copy`? in `cmd+j=copi`
keybind = cmd+j=copy
keybind = cmd+j=paste      →  `keybind`: `cmd+j` is already bound to `copy` at bamboo.conf:12; `paste` replaces it
```

Hay conflicto solo entre dos líneas tuyas con acciones distintas para el mismo atajo; prevalece la última. Redefinir uno de por defecto no avisa. Todavía no existen las acciones `move_sidebar`, `resize_sidebar`, `select_all` ni `quit`: una línea que las nombre se acepta y no hace nada hasta su incremento. Una línea de secuencia con una de esas acciones se valida (cada paso) y no hace nada.

## Prioridad

1. Atajos del usuario.
2. Atajos por defecto.
3. Codificación de la tecla hacia el PTY.

Los atajos habituales de edición de texto en macOS (como `cmd+backspace`) funcionan sin configurar nada, porque forman parte de los atajos por defecto. Un atajo del usuario para la misma combinación **sobrescribe** al de por defecto; `unbind` lo desactiva.

## Secuencias

Una secuencia es un atajo de varios pasos, como `ctrl+a>c`. Al pulsar el primer paso Bamboo **espera** el siguiente, y la tecla no llega al programa.

- **Espera**: `keybind-sequence-timeout` (defecto `1000ms`; `500ms`, `2s`; de `0` a `60s`) es la espera máxima **entre pasos**: cada paso la renueva. `0` no tiene plazo: la secuencia espera hasta otra tecla o `escape`.
- **Indicador**: mientras hay una secuencia pendiente, un aviso abajo a la derecha de la ventana muestra los pasos pulsados: `ctrl+a …`. Desaparece al acabar la secuencia. Ver [Avisos](#avisos).
- **Una tecla que no sigue la secuencia la cancela y no se pierde**: las teclas que esperaban se envían al programa, en orden, como si se hubieran tecleado (`ctrl+a` llega como `^A`), y la tecla que rompió la secuencia se trata de nuevo: puede ser un atajo, el principio de otra secuencia o una tecla normal. Lo mismo pasa si se agota la espera.
- **`escape` aborta sin enviar nada**: sirve para cancelar un líder sin que el shell reciba `^A`. Si `escape` es un paso de la secuencia (`ctrl+a>escape=…`), es un paso normal.
- **Perder el foco** de la ventana o **recargar** una configuración en la que cambian los atajos cancela la secuencia sin enviar nada.
- **Un atajo o el principio de una secuencia, no las dos cosas**: `ctrl+a=copy` y `ctrl+a>c=paste` chocan. Avisa en la línea de la segunda y prevalece la última (la otra deja de existir). `ctrl+a=unbind` quita también todo lo que empieza por `ctrl+a`; `ctrl+a>c=unbind` quita solo esa secuencia.
- Una secuencia que empieza por un atajo de por defecto lo sustituye (`keybind = cmd+k>x=copy` deja `cmd+k` solo como principio de secuencia), sin aviso.
- Las acciones de desplazamiento (`scroll_*`) no valen en la pantalla alternativa, tampoco como final de una secuencia.

## Enviar texto

`send_text:<texto>` escribe el texto en el programa como si lo tecleases: la vista vuelve al final y la selección se borra. Vale en la pantalla principal y en la alternativa, y también al final de una secuencia (`ctrl+a>g=send_text:git status\n`).

```
keybind = cmd+g=send_text:git status\n       # escribe «git status» y lo ejecuta
keybind = ctrl+a>l=send_text:ls -la\n        # en una secuencia
keybind = alt+up=send_text:\x1b[A            # la flecha arriba (el comando anterior del shell)
keybind = cmd+shift+c=send_text:\x03         # ^C
```

- **El texto es todo lo que sigue al primer `:`**, tal cual y sin comillas: puede llevar `=`, `:`, `>`, `+`, comillas y espacios, también al principio (`send_text: ls`). Las mayúsculas cuentan. Los caracteres no ASCII (`ñ`, `→`) se escriben directamente.
- **Escapes**:

  | Escape | Byte |
  |---|---|
  | `\xNN` | El byte `NN`, en hexadecimal con dos dígitos (`\x1b` es `ESC`, `\x03` es `^C`) |
  | `\n` | Salto de línea (`0x0a`); el shell lo toma como `Enter` |
  | `\r` | Retorno de carro (`0x0d`) |
  | `\t` | Tabulador (`0x09`) |
  | `\\` | Una `\` |

  Cualquier otro escape es un error (`\e` o `\033` no valen: se escribe `\x1b`), y también lo son un `\x` sin dos dígitos, una `\` al final y un texto vacío. Se avisa en la línea, como los demás errores.
- **Lo que el archivo no conserva**: los espacios del final de la línea se recortan y un `#` después de un espacio empieza un comentario. Para enviarlos se escriben `\x20` y `\x23`: `send_text:echo \x23 nota`.
- `+show-config` escribe el texto en una forma que se lee igual: `\n`, `\r` y `\t` por su nombre, el resto de bytes de control como `\xNN` y esos dos casos escapados.
- **Los bytes van tal cual**, sin pegado entre corchetes ni el aviso de varias líneas: `send_text:ls\n` ejecuta `ls`.
- Dos líneas para el mismo atajo con el mismo texto no son conflicto, aunque estén escritas distinto (`\n` y `\x0a`).

## Avisos

Lo que no tiene otro sitio donde verse sale en un aviso pequeño **abajo a la derecha** de la ventana, en la última fila, con los colores del terminal invertidos (el texto en el color del fondo y el fondo en el del texto) y opaco aunque `background-opacity` sea menor que 1:

- **Una secuencia pendiente** (` ctrl+a … `): mientras espera el siguiente paso.
- **«Copied»** al copiar la selección: dura `notice-duration` (defecto `500ms`; `0` lo desactiva, ver [configuración](configuracion.md)).

Se ve uno a la vez y la secuencia manda. El aviso tapa el final de la última fila mientras se ve, pero no cambia el terminal: al irse, la fila está como estaba. Un texto más largo de 32 celdas (o del ancho de la ventana) se corta con `…`.

## Atajos por defecto (macOS)

| Atajo | Acción |
|---|---|
| `cmd+t` / `cmd+alt+w` | `new_tab` / `close_tab` |
| `cmd+d` / `cmd+shift+d` / `cmd+alt+d` | `split` / `split_down` / `split_right` |
| `cmd+w` | `close_pane` (con un solo panel, cierra la pestaña) |
| `cmd+ctrl+←` `→` `↑` `↓` | `focus_pane:left` / `right` / `up` / `down` |
| `cmd+shift+]` / `cmd+shift+[` | `next_tab` / `previous_tab` |
| `cmd+1` … `cmd+9` | `goto_tab:N` |
| `cmd+shift+b` | `toggle_sidebar` |
| `cmd+shift+p` (mantenido) | `peek_sidebar` |
| `cmd+shift+l` | `move_sidebar:toggle` (izquierda ↔ derecha) |
| `cmd+n` / `cmd+shift+w` | `new_workspace` / `close_workspace` |
| `cmd+alt+down` / `cmd+alt+up` | `next_workspace` / `previous_workspace` |
| `cmd+ctrl+1` … `cmd+ctrl+9` | `goto_workspace:N` |
| `cmd+shift+r` | `rename_tab` |
| `cmd+c` / `cmd+v` | `copy` / `paste` |
| `cmd+plus` / `cmd+minus` / `cmd+0` | `increase_font_size` / `decrease_font_size` / `reset_font_size` |
| `cmd+backspace` | `send_text:\x15` (borra hasta el inicio de la línea) |
| `ctrl+backspace` | `send_text:\x17` (borra la palabra anterior) |
| `alt+backspace` | `send_text:\x1b\x7f` (borra la palabra anterior en zsh) |
| `cmd+left` / `cmd+right` | `send_text:\x01` / `send_text:\x05` (inicio y fin de la línea) |
| `alt+left` / `alt+right` | `send_text:\x1bb` / `send_text:\x1bf` (palabra anterior y siguiente) |
| `shift+pageup` / `shift+pagedown` | `scroll_up` / `scroll_down` (una página: las filas de la pantalla menos una) |
| `cmd+home` / `cmd+end` | `scroll_to_top` / `scroll_to_bottom` |
| `cmd+k` | `clear_screen` |
| `cmd+f` | `search` |
| `cmd+shift+up` / `cmd+shift+down` | `jump_to_prompt:-1` / `jump_to_prompt:+1` |
| `cmd+shift+a` | `select_command_output` |
| `cmd+,` | `open_config` |
| `cmd+shift+,` | `reload_config` |
| `cmd+ctrl+f` | `toggle_fullscreen` |
| `cmd+q` | `quit` |

En Linux, `cmd` se sustituye por `ctrl+shift`.

### Historial

El historial de la pantalla principal se recorre con la rueda (una muesca son 3 filas), con el trackpad (una fila por cada alto de celda recorrido) y con los atajos `scroll_*` de arriba. Mientras lees, la salida nueva no mueve lo que ves; al teclear algo que va al shell, o con `cmd+end`, la vista vuelve al final. En la pantalla alternativa (`vim`, `less`) no hay historial: la rueda envía flechas y los atajos de arriba llegan a la aplicación. Con el ratón reportado, la rueda va a la aplicación.

> **Hoy los atajos de desplazamiento son los de la tabla por defecto**, y ya no son fijos en el código: `scroll_up`, `scroll_down`, `scroll_to_top` y `scroll_to_bottom` están en la tabla de atajos. Se redefinen con `keybind =`. Solo valen en la pantalla principal.

### Prompts

Con la integración de zsh ([integracion-zsh.md](integracion-zsh.md)), cada prompt y el inicio de la salida de cada comando quedan marcados en sus filas, también en el historial:

- `jump_to_prompt:N` deja arriba de la vista el prompt `N` posiciones hacia atrás (`-1`) o hacia delante (`+1`). `N` es un entero distinto de 0; si hay menos prompts, va al más lejano. Si el prompt está en las últimas filas, la vista vuelve al final.
- `select_command_output` selecciona por filas la salida del comando que está bajo el ratón, sin el prompt ni las filas en blanco del final. Si el ratón no está sobre el texto, o ese comando no tiene salida, la del último comando que la tenga. `cmd+c` la copia.

Las marcas se pierden al borrar la pantalla entera o el historial (`clear`, `cmd+k`). Solo en la pantalla principal.

### Selección y portapapeles

**Ratón** (el botón izquierdo, en la pantalla principal y en la alternativa):

| Gesto | Qué selecciona |
|---|---|
| Arrastrar | Celda a celda, en orden de lectura |
| Doble clic (y arrastrar) | Una palabra; arrastrar crece por palabras |
| Triple clic (y arrastrar) | Una línea; arrastrar crece por líneas |
| Clic sin arrastrar | Nada: borra la selección |

- Los clics deben ir en la misma celda y a menos de 400 ms uno del otro; el cuarto vuelve a empezar.
- Una palabra son letras, dígitos y `_-.~/:@%+#`, así que una ruta, una URL corta o un `--flag` se seleccionan de un doble clic.
- Arrastrar por encima o por debajo del texto desplaza la vista una fila por cada movimiento del ratón (solo en la pantalla principal), y la selección sigue creciendo. La selección está anclada a las líneas, no a la pantalla: sigue sobre su texto aunque llegue salida nueva o te desplaces por el historial.
- Con el ratón reportado (`vim` con `mouse=a`, `htop`), el arrastre va a la aplicación; con `shift` pulsado selecciona Bamboo.

**Teclado:**

| Atajo | Qué hace |
|---|---|
| `cmd+c` | Copia la selección y muestra el aviso «Copied» (no hace nada sin selección; `ctrl+c` sigue siendo `^C`) |
| `cmd+v` | Pega el portapapeles |
| `shift+←` `→` `↑` `↓` | Con una selección hecha, mueve el extremo libre una celda o una fila; sin selección, la tecla va a la aplicación |

- Una selección de palabra o de línea pasa a simple al crecer con el teclado. Cruzar el ancla da la vuelta a la selección, y la vista se desplaza para mantener visible el extremo.
- Teclear algo que va al shell borra la selección.

**Qué se copia.** El texto tal como se ve, sin los blancos del final de cada fila y con un `\n` entre filas. Las filas que el terminal partió por el ancho de la pantalla (una línea larga, una URL) se unen sin `\n` y sin recortar nada, así que se pegan como se escribieron; un salto de línea real sí lleva `\n`. Solo se copia texto plano.

**Qué se pega.** Si la aplicación pidió el pegado entre corchetes (`?2004`, lo que hacen `zsh` y `vim`), el texto va entre `ESC [ 200 ~` y `ESC [ 201 ~` tal cual. Si no, cada salto de línea llega como `Enter` (`\r`). En los dos casos se quitan los caracteres de control (salvo tabulador y saltos de línea) y la secuencia `ESC [ 201 ~`, para que un texto pegado no pueda cerrarse a sí mismo. Pegar vuelve la vista al final.

**Aviso de varias líneas.** Si el texto tiene al menos `paste-warn-lines` líneas (defecto `2`) y la aplicación **no** pidió el pegado entre corchetes, un diálogo pregunta antes de pegar, porque el shell ejecutaría cada línea al recibirla. Con el pegado entre corchetes no se pregunta, porque la aplicación distingue un pegado de lo que se teclea. `paste-warn-lines = 0` lo desactiva. El color de la selección es `selection-background` ([configuración](configuracion.md)).

> **`cmd+c` y `cmd+v` son atajos por defecto** (`copy` y `paste`); se redefinen con `keybind =`. `shift`+flechas para crecer la selección sigue fijo, porque solo vale con una selección hecha; `select_all` y crecer por palabras no existen aún.

### Enlaces

Con `cmd` pulsado, el enlace bajo el puntero se subraya y el puntero es una mano; `cmd+clic` lo abre ([H11.2](specs/H11.2-links/spec.md)). Son enlaces las URLs del texto que empiezan por `http://`, `https://`, `ftp://`, `file://` o `mailto:` (sin los signos de puntuación del final, y cruzando las filas que partió el ancho) y los hipervínculos que marca un programa con `OSC 8` (`ls --hyperlink`, `delta`), que van a su destino aunque el texto diga otra cosa. `http`, `https`, `ftp` y `mailto` se abren con la aplicación del sistema; un `file://` de este Mac no se abre nunca: se muestra en Finder, seleccionado, para que un enlace no pueda ejecutar un programa (si no existe, aparece el aviso «File not found»). Los demás esquemas no hacen nada. `cmd+clic` gana a la aplicación que usa el ratón (`vim` con `mouse=a`); fuera de un enlace hace lo de siempre.

### Notas de los atajos por defecto

- La tabla trae los atajos de las acciones que ya existen. De las pestañas existen `new_tab` (`cmd+t`, [H8.1](specs/H8.1-open-tabs/spec.md)), que abre una pestaña al final con su propia shell y la activa, y `close_tab` (`cmd+w`, [H8.2](specs/H8.2-close-tabs/spec.md)), que cierra la activa. Si en ella hay un programa en primer plano distinto de la shell (`vim`, `cargo run`), un diálogo pregunta antes de cerrar; un trabajo en segundo plano (`sleep 100 &`) no pregunta, aunque al cerrar también termina. Al cerrar la última pestaña se cierra la ventana. `next_tab` (`cmd+shift+]`) y `previous_tab` (`cmd+shift+[`) activan la de la derecha y la de la izquierda dando la vuelta, y `goto_tab:N` (`cmd+1` … `cmd+9`) la pestaña `N` contando desde 1, o la última si hay menos: `cmd+9` es siempre la última con hasta 9 pestañas ([H8.3](specs/H8.3-switch-tabs/spec.md)). `goto_tab` sin un número desde 1 avisa como cualquier línea mal escrita. `rename_tab` (`cmd+shift+r`, [H8.5](specs/H8.5-rename-reorder-tabs/spec.md)) convierte el título de la activa en un campo dentro de la barra: mientras dura, las teclas van al campo y no a la shell ni a los atajos (`enter` guarda, `escape` cancela, `cmd+a` selecciona todo, `cmd+v` pega). De las ventanas existe `new_workspace` (`cmd+n`, `ctrl+shift+n` en Linux, [H9.1](specs/H9.1-window-list/spec.md)), que abre una ventana al final de la barra lateral con una pestaña y la muestra, `toggle_sidebar` (`cmd+shift+b`, `ctrl+shift+b` en Linux, [H9.2](specs/H9.2-sidebar-collapse/spec.md)), que repliega la barra lateral a su columna de iconos o la despliega, y desde [H9.4](specs/H9.4-workspace-management/spec.md) `close_workspace` (`cmd+shift+w`, `ctrl+alt+shift+w` en Linux, donde `ctrl+shift+w` ya es `close_tab`), que cierra la ventana activa con todas sus pestañas (pregunta antes si en alguna corre un programa, como `close_tab`), y `rename_workspace`, sin atajo por defecto, que abre el nombre de la ventana activa en su entrada de la barra lateral, con las mismas teclas que `rename_tab`. Desde [H9.5](specs/H9.5-workspace-navigation/spec.md), `next_workspace` (`cmd+alt+down`) y `previous_workspace` (`cmd+alt+up`) activan la ventana de abajo y la de arriba de la barra lateral dando la vuelta, y `goto_workspace:N` (`cmd+ctrl+1` … `cmd+ctrl+9`) la ventana `N` contando desde 1, o la última si hay menos; funcionan también con la barra replegada. `goto_workspace` sin un número desde 1 avisa como cualquier línea mal escrita. Desde [H9.7](specs/H9.7-peek-sidebar/spec.md), `peek_sidebar` (`cmd+shift+p`, `ctrl+shift+p` en Linux) se mantiene pulsado: con la barra lateral replegada, la muestra desplegada por encima del terminal, sin cambiar su tamaño, hasta que se suelta la tecla o cualquiera de sus modificadores, se elige o se abre una ventana, o Bamboo pierde el foco; con la barra desplegada no hace nada. Con `sidebar-visible = false` ([H9.8](specs/H9.8-hidden-sidebar/spec.md)) `peek_sidebar` la asoma desde el borde de la ventana y `toggle_sidebar` no hace nada; los demás atajos de ventanas funcionan igual. Renombrar una ventana con la barra asomada la deja asomada hasta terminar la edición. Al final de una secuencia (`ctrl+a>p=peek_sidebar`) se mantiene la última tecla. Los demás de pestañas, ventanas, barra lateral, `quit` y `jump_to_prompt` entran con su incremento.
- Paneles ([H13.1](specs/H13.1-split-panes/spec.md)): `split` (`cmd+d`) divide el panel activo a lo largo de su lado más largo, como el diseño *dwindle* de Hyprland: si es más ancho que alto, el nuevo va a la derecha; si no, debajo. Dividiendo una y otra vez, los paneles forman una espiral. `split_right` (`cmd+alt+d`) y `split_down` (`cmd+shift+d`; `ctrl+alt+d` en Linux) fuerzan la dirección. El panel nuevo arranca su shell en la carpeta del activo y recibe el foco; si alguna mitad se quedaría con menos de 10 columnas o 3 filas, no se divide y lo avisa («Too small to split»). `close_pane` (`cmd+w`) cierra el panel activo, preguntando antes si corre un programa, y su vecino ocupa el sitio; con un solo panel cierra la pestaña. Por eso `close_tab` pasa a `cmd+alt+w` (`ctrl+alt+w` en Linux) y cierra la pestaña con todos sus paneles. `focus_pane:left|right|up|down` (`cmd+ctrl+flechas`; `ctrl+alt+flechas` en Linux, [H13.2](specs/H13.2-pane-focus-resize/spec.md)) da el foco al panel de al lado en esa dirección: de los que tocan ese lado, el que más comparte de él; sin ninguno no hace nada (no da la vuelta). El tamaño de los paneles se cambia con el ratón: arrastrando la línea entre dos de ellos, o con `cmd` (`alt` en Linux) + rueda o dos dedos, o + clic derecho arrastrando, sobre el panel ([interfaz](interfaz.md)); no hay acción de teclado para eso.
- Una combinación debe coincidir **exactamente** con los modificadores. La tecla es la que se pulsa sin `shift` ni `option`: `cmd+shift+,` es la tecla `,` con `shift`, en cualquier teclado.
- `cmd+plus`, `cmd+equal` y `cmd+shift+equal` suben la fuente. El tamaño elegido con los atajos es de la sesión (entre 6 y 72 pt, de 1 en 1): no se escribe en el `.conf` y una recarga lo respeta salvo que `font-size` cambie en el archivo; `cmd+0` vuelve al del archivo.
- `cmd+k` (`clear_screen`) vacía el historial y envía `^L` al shell, que borra la pantalla y pinta el prompt arriba. En la pantalla alternativa no hace nada.
- `cmd+shift+,` (`reload_config`) recarga la configuración ya, como `SIGUSR2`.
- `cmd+f` (`search`, [H11.1](specs/H11.1-search/spec.md)) abre una caja de búsqueda arriba a la derecha del terminal, sin cambiar su tamaño, con el último texto buscado en esa pestaña ya seleccionado. Mientras está abierta, las teclas van al campo como al renombrar una pestaña (`cmd+a`, `cmd+v`, flechas, borrar). Se busca el texto tal cual; si no tiene mayúsculas, sin distinguirlas. Al escribir se resaltan las coincidencias y se salta a la más reciente desde abajo de lo que se ve; `enter` o `cmd+g` van a la anterior (hacia arriba) y `shift+enter` o `cmd+shift+g` a la siguiente, dando la vuelta. La caja dice `posición/total`. `escape`, un clic en el terminal o cambiar de pestaña o de ventana la cierran: la coincidencia actual queda seleccionada para copiarla con `cmd+c`. `cmd+f` con la caja abierta selecciona su texto. En `vim` o `less` se busca solo en la pantalla.
- Las teclas muertas (`´`, `~`, `¨` en un teclado español) y los métodos de entrada de chino, japonés o coreano muestran el texto a medio componer subrayado en el cursor, o en el campo que se esté editando, sin enviarlo a la shell; al terminar llega el carácter final y al cancelar no queda nada ([H11.5](specs/H11.5-ime-preedit/spec.md)). La ventana de candidatos del sistema se abre bajo el cursor. Cambiar de pestaña o de ventana, o perder el foco, cancela la composición.
- **Todavía sin efecto**: `cmd+,` (`open_config`, H7.6) consume la tecla pero no hace nada.
- En Linux `cmd` es `ctrl+shift`, salvo `open_config`, que es `ctrl+,` (`cmd+,` y `cmd+shift+,` coincidirían en `ctrl+shift+,`), `goto_workspace:N`, que es `ctrl+alt+1` … `ctrl+alt+9` (`ctrl+shift+N` ya es `goto_tab:N`), y `toggle_fullscreen`, que es `f11` sin modificadores, como en GNOME Terminal y Konsole. Por eso en Linux `f11` no llega a los programas salvo con `keybind = f11=unbind`.
- `cmd+ctrl+f` (`toggle_fullscreen`) usa la pantalla completa **nativa** de macOS, la del botón verde: la ventana pasa a su propio escritorio con la animación del sistema. El atajo y el botón comparten estado: uno saca de la pantalla completa en la que se entró con el otro. Al entrar y salir la rejilla y el tamaño del shell se ajustan como al redimensionar la ventana. Vale también dentro de `vim` o `less`.
- Sin atajo, `cmd+backspace` no envía nada, `alt+backspace` envía `ESC DEL` y `alt+←` la secuencia xterm: las convenciones de macOS viven solo en la tabla.

## Acciones disponibles

| Grupo | Acciones |
|---|---|
| Pestañas | `new_tab`, `close_tab`, `next_tab`, `previous_tab`, `goto_tab:N`, `rename_tab` |
| Paneles | `split`, `split_right`, `split_down`, `close_pane`, `focus_pane:left\|right\|up\|down` |
| Ventanas (barra lateral) | `new_workspace`, `close_workspace`, `rename_workspace`, `next_workspace`, `previous_workspace`, `goto_workspace:N` |
| Barra lateral | `toggle_sidebar`, `peek_sidebar`, `move_sidebar:left\|right\|toggle`, `resize_sidebar:±N` |
| Edición | `copy`, `paste`, `select_all`, `clear_screen` |
| Navegación | `scroll_up`, `scroll_down`, `scroll_to_top`, `scroll_to_bottom`, `jump_to_prompt:±N`, `select_command_output`, `search` |
| Fuente | `increase_font_size`, `decrease_font_size`, `reset_font_size` |
| Ventana | `toggle_fullscreen` |
| Aplicación | `open_config`, `reload_config`, `quit` |
| Texto | `send_text:<texto>` |
| Control | `unbind` |

## Listar acciones y atajos

`bamboo +list-actions` imprime las acciones que se pueden poner en un atajo, una por línea y con lo que hacen. Las que aún no hacen nada salen marcadas «(not available yet)» y las de desplazamiento «(main screen only)». No lee la configuración.

```
$ bamboo +list-actions
copy                Copies the selection to the clipboard
paste               Pastes the clipboard
…
send_text:<text>    Writes <text> to the shell, with \xNN, \n, \r, \t and \\ escapes
unbind              Leaves the shortcut without an action, so the key goes to the program
```

`bamboo +list-keybinds` imprime los atajos activos, los que usaría la ventana: los de por defecto de la plataforma con tus líneas `keybind` aplicadas encima. Con `--default` imprime solo los de por defecto, sin leer el archivo. Los avisos de la configuración van a la salida de errores.

```
$ bamboo +list-keybinds
cmd+c            copy
ctrl+a>c         copy
cmd+v            paste
…
cmd+backspace    send_text:\x15
```

- Los atajos van **agrupados por acción**, en el orden de la tabla de arriba (los `send_text` al final), y dentro de cada acción por orden alfabético. Para buscar una tecla: `bamboo +list-keybinds | grep cmd+k`.
- Atajo y acción salen en forma canónica: cada línea es un `keybind` cambiando los espacios por `=` (`keybind = ctrl+a>c=copy`).
- Las acciones de incrementos futuros no salen en ninguna de las dos listas: se aceptan en el `.conf` y no hacen nada.

## Codificación hacia el PTY

Las teclas que no coinciden con ningún atajo se codifican como bytes para el programa en ejecución:

- Modo legado para teclas de edición, cursores y funciones.
- Protocolo de teclado de kitty, nivel «desambiguar» (`CSI > 1 u`), cuando la aplicación lo solicita: `Escape`, `Enter`, `Tab` y `Backspace` con modificadores, y las teclas con `ctrl` o Meta, se envían como `CSI … u`. Así Claude Code, `fish` o `neovim` distinguen `shift+Enter` de `Enter`. Los programas que no lo piden reciben los bytes de siempre.
- Para que `shift+Enter` haga algo distinto en un programa que no pide el protocolo, se puede redefinir: `keybind = shift+enter=send_text:\x1b\r` (envía `ESC` + `Enter`, que muchos programas toman como salto de línea).
- `macos-option-as-alt` controla si `option` envía Meta (`ESC` + tecla) para atajos de zsh como `alt+b` o `alt+f`. Por defecto está en `false` y `option` compone los caracteres especiales del teclado.
