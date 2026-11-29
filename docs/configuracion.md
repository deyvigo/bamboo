# Configuración

Bamboo se configura con un archivo de texto `.conf`.

## Ubicación

En orden de prioridad:

1. `$BAMBOO_CONFIG`
2. `$XDG_CONFIG_HOME/bamboo/bamboo.conf`
3. `~/.config/bamboo/bamboo.conf`

Se usa el primero que exista. Si `$BAMBOO_CONFIG` apunta a un archivo que no existe se avisa y se siguen buscando los demás. Sin archivo, Bamboo arranca con los valores por defecto.

`Bamboo.app` abierta desde el Finder, Spotlight o el Dock no recibe las variables de la shell, así que no ve `$BAMBOO_CONFIG` ni `$XDG_CONFIG_HOME` exportadas en `.zshrc`: lee `~/.config/bamboo/bamboo.conf` ([H12.3](specs/H12.3-app-bundle/spec.md)).

Aparte de la configuración, Bamboo guarda al cerrarse lo que recuerda entre sesiones (el tamaño y la posición de la ventana y el ancho de la barra lateral, con si estaba replegada) en `$XDG_STATE_HOME/bamboo/state.conf`, o en `~/.local/state/bamboo/state.conf`. Ese archivo lo escribe Bamboo y no se edita; borrarlo vuelve al tamaño de 80 × 24, a la posición que elige macOS y a la barra replegada ([H9.6](specs/H9.6-remember-size/spec.md), [H9.9](specs/H9.9-remember-position/spec.md)).

### Qué se aplica hoy

El archivo se lee al arrancar y de nuevo cada vez que se guarda (ver [Recarga en caliente](#recarga-en-caliente)). De las claves de abajo se aplican `theme`, `include`, `font-size`, `background`, `foreground`, `cursor-color`, `palette`, `window-padding-x`, `window-padding-y`, `cursor-style`, `cursor-blink`, `cursor-blink-style`, `background-opacity`, `background-blur`, `font-features`, `font-ligatures-cursor`, `font-weight`, `font-weight-bold`, `line-height`, `letter-spacing`, `scrollback-lines`, `scrollback-limit`, `selection-background`, `search-background`, `search-current-background`, `window-save-state`, `quit-after-last-window-closed`, `pane-border`, `pane-border-color`, `pane-border-inactive-color`, `pane-border-width`, `pane-border-radius`, `pane-gap`, `log-level`, `paste-warn-lines`, `bar-font-family` y `font-family` (todas sus líneas). El resto se acepta y se ignora.

## Sintaxis

- `clave = valor`, una por línea. Se ignoran los espacios alrededor de `=`.
- Un comentario empieza con `#` al principio de la línea, o con un `#` precedido de un espacio y seguido de otro espacio o del final de la línea. Así `#1a1b26` es un color y `# nota` es un comentario.
- Las claves repetibles (`keybind`, `font-family`, `palette`) se acumulan en orden.
- `clave =` (vacío) restablece el valor por defecto.
- `include = ruta.conf` carga otro archivo en ese punto (ver [Temas e include](#temas-e-include)).
- Los errores **no abortan** el arranque: la línea inválida se avisa con su número (ver [Errores](#errores)) y el resto del archivo se aplica.
- Las claves de esta página que Bamboo aún no aplica se ignoran sin aviso.
- **Recarga en caliente** al guardar el archivo y, desde fuera, con `SIGUSR2`. La acción `reload_config` y su atajo llegan con el incremento 7.

## Referencia de claves

### Fuente

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `font-family` | texto (repetible) | fuente monoespaciada del sistema | Familia principal, buscada por nombre en las fuentes del sistema y del usuario (sin distinguir mayúsculas ni espacios). Las siguientes son de respaldo: se consultan en orden para los caracteres que la anterior no tiene y, si ninguna lo tiene, el sistema da una (CJK, emoji, símbolos). Una familia que no existe se salta y se avisa por su nombre en el log, y en el título de la ventana solo si iba antes de la fuente que se usó (`Bamboo: font family not found: X`); si ninguna existe se usa la del sistema. Cambiarlas se aplica al guardar |
| `font-size` | número | `14` | Tamaño en puntos |
| `font-weight` | nombre o entero de 1 a 1000 | `regular` | Peso del texto normal. Nombres: `thin` 100, `extralight` 200, `light` 300, `regular` 400, `medium` 500, `semibold` 600, `bold` 700, `extrabold` 800, `black` 900. Una fuente variable (eje `wght`) se dibuja con ese peso; una estática usa la cara de la familia de peso más cercano (en un empate, la más pesada). Se aplica al guardar |
| `font-weight-bold` | nombre o entero de 1 a 1000 | `bold` | Peso del texto en negrita, con los mismos valores. Si la familia no tiene una cara más pesada y no es variable, la negrita se ve como el texto normal (no hay negrita sintética). Se aplica al guardar |
| `font-features` | lista | `calt, liga` | Características OpenType separadas por comas; el prefijo `-` desactiva (`-liga, -calt`). Se aplica al guardar |
| `font-ligatures-cursor` | `keep` \| `break` | `keep` | Qué hace una ligadura cuando el cursor está encima: `keep` la deja entera y `break` dibuja sus caracteres sueltos, para editarlos. Rompe mientras el cursor es visible, sin mirar el parpadeo ni el foco. Se aplica al guardar |
| `line-height` | número de 0.5 a 3 | `1` | Multiplica la altura de la celda; el espacio de más o de menos se reparte por igual arriba y abajo del texto. Con menos de 1 la tinta que sobresale se recorta en el borde de la celda. Cambia las filas del terminal. Se aplica al guardar |
| `letter-spacing` | número de −10 a 50 | `0` | Ancho que se suma a cada celda, en puntos (se escala con la pantalla, como `font-size`); puede ser negativo. El texto queda centrado en la celda. Cambia las columnas del terminal. Se aplica al guardar |

### Colores y tema

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `theme` | nombre o ruta | — | Tema incluido (`tokyo-night`, `dracula`, `gruvbox-dark`, `solarized-dark`) o archivo. Es la base del archivo: lo que escribes gana |
| `background` | color `#rrggbb` | oscuro | Fondo |
| `foreground` | color | claro | Texto |
| `cursor-color` | color | = `foreground` | Cursor |
| `selection-background` | color | `foreground` al 30 % sobre `background` | Fondo del texto seleccionado; el texto conserva su color |
| `search-background` | color | color 3 de la paleta | Fondo de las coincidencias de una búsqueda (`cmd+f`); su texto toma el color de `background` |
| `search-current-background` | color | `#ff9e64` | Fondo de la coincidencia actual de una búsqueda |
| `palette` | `N=#rrggbb` (repetible) | paleta estándar | Colores 0–255 |
| `background-opacity` | número de 0 a 1 | `1` | Cuánto se ve del fondo: `1` es opaco, `0.8` deja pasar el 20 % de lo de detrás y `0` es transparente. Ver [Transparencia](#transparencia) |
| `background-blur` | `true`, `false` o un entero de 0 a 100 | `false` | Desenfoque de lo que hay detrás de la ventana: `true` es 20 y un entero es la intensidad. Solo se nota con `background-opacity` menor que 1 |

### Cursor

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `cursor-style` | `block` \| `bar` \| `underline` | `block` | Forma inicial |
| `cursor-blink` | booleano | `true` | Parpadeo |
| `cursor-blink-style` | `blink` \| `expand` | `blink` | Cómo parpadea: `blink` se enciende y se apaga; `expand` se encoge hasta desaparecer desde su centro y vuelve a crecer. Ver [Estilo del parpadeo](#estilo-del-parpadeo) |

### Ventana

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `window-padding-x` | entero | `8` | Margen horizontal |
| `window-padding-y` | entero | `6` | Margen vertical |
| `window-save-state` | `always` \| `never` | `never` | Con `always`, al cerrar Bamboo se guardan los espacios de la barra lateral y sus pestañas (nombres, colores, carpetas, activos) y al abrirlo se vuelven a crear, cada pestaña con una shell nueva en su carpeta ([H11.3](specs/H11.3-restore-state/spec.md)). Con `never` no se guarda nada y se borra lo guardado. El tamaño y el sitio de la ventana se recuerdan siempre |
| `quit-after-last-window-closed` | `true` \| `false` | `false` | Con `false`, como en el resto de apps de macOS, cerrar la ventana la quita y Bamboo sigue en el Dock; un clic en su icono abre una nueva. Con `true`, cerrar la ventana termina Bamboo. Se aplica al cerrar la ventana ([H12.5](specs/H12.5-macos-window/spec.md)) |
| `log-level` | nivel, `objetivo=nivel` o varios separados por comas | `info` | Qué escribe Bamboo en su registro (ver [Diagnóstico](#diagnóstico)). `BAMBOO_LOG`, si está, gana. Se aplica al guardar el archivo ([H12.4](specs/H12.4-diagnostics/spec.md)) |

### Pestañas

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `tab-bar-height` | entero | `32` | Altura de la barra (aún no se aplica: es fija en 32, [H8.1](specs/H8.1-open-tabs/spec.md)) |
| `bar-font-family` | texto | `system` | Fuente de la barra de pestañas y de la barra lateral. `system` es la de la interfaz del sistema (SF Pro en macOS; en Linux, la primera de Cantarell, Ubuntu, Noto Sans y DejaVu Sans); otro valor es una familia, buscada como `font-family`. Si no existe se avisa en el log y se usa la del sistema. El texto de las barras se coloca por el ancho de cada letra; el tamaño sigue al de `font-size`. Cambiarla se aplica al guardar ([H8.10](specs/H8.10-bar-font/spec.md)) |
| `tab-min-width` | entero | `12` | Lo más estrecha que se hace una pestaña, en celdas (de 4 a 24); con más pestañas de las que caben, la barra se desplaza y las que salen se apilan en los bordes ([H8.7](specs/H8.7-many-tabs/spec.md), [H8.8](specs/H8.8-tab-bar-style/spec.md)) |
| `tab-bar-background` | color | un tono del fondo hacia el texto (8 %) | Zona de pestañas, la píldora de arriba de la ventana ([H8.8](specs/H8.8-tab-bar-style/spec.md)) |
| `tab-bar-border` | color | el texto al 40 % sobre el fondo | Borde de la pestaña activa y aro de la `×` bajo el puntero ([H8.8](specs/H8.8-tab-bar-style/spec.md)) |
| `pane-border` | `true` \| `false` | `true` | Dibuja cada panel dentro de un borde redondeado, también si es el único de la pestaña ([H13.1](specs/H13.1-split-panes/spec.md)). Se aplica al guardar |
| `pane-border-color` | color | el de `tab-bar-border` | Borde del panel con el foco. Se aplica al guardar |
| `pane-border-inactive-color` | color | `pane-border-color` al 40 % sobre el fondo | Borde de los paneles sin foco. Se aplica al guardar |
| `pane-border-width` | número de 0.5 a 8 (puntos) | `1` | Grosor del borde. Se aplica al guardar |
| `pane-border-radius` | número de 0 a 24 (puntos) | `8` | Radio de las esquinas; `0` las deja rectas. Se aplica al guardar |
| `pane-gap` | número de 0 a 32 (puntos) | `4` | Espacio alrededor de cada panel: el mismo entre dos paneles que hasta el borde del terminal. `window-padding-x/y` queda dentro del borde, entre él y el texto. Se aplica al guardar |
| `bar-radius` | número de 0 a 18 | `6` | Radio de las esquinas, en puntos, de las cajas de las dos barras: las pestañas y su zona, el cuadrado del `+`, el botón `New Space`, las entradas de la barra lateral y la caja de búsqueda. Nunca pasa de la mitad del lado más corto; `0` deja las esquinas rectas ([H8.11](specs/H8.11-bar-borders/spec.md)) |
| `bar-border-width` | número de 0 a 4 | `1` | Grosor, en puntos, de todos los bordes de las dos barras: la pestaña activa y las que tienen el ratón encima, el aro de la `×`, las entradas de la barra lateral, `New Space`, el `+` y los iconos con borde. Como mínimo un píxel; `0` los quita ([H8.11](specs/H8.11-bar-borders/spec.md)) |
| `tab-bar-opacity` | número de 0 a 1 | la mitad de transparente que `background-opacity` | Opacidad de la zona de pestañas. Con la ventana translúcida, lo que deja ver de detrás; con la ventana opaca, cuánto de su color se pone sobre el del terminal ([H8.8](specs/H8.8-tab-bar-style/spec.md)) |
| `tab-activity-color` | color | color 4 de la paleta | Línea bajo una pestaña en segundo plano que escribió algo desde la última vez que se vio ([H8.6](specs/H8.6-tab-activity/spec.md)), y a la derecha de la entrada de la barra lateral de una ventana oculta con alguna pestaña así ([H10.4](specs/H10.4-window-activity/spec.md)) |
| `tab-show-close-button` | `always` \| `hover` \| `never` | `hover` | Botón de cerrar |
| `tab-title-format` | plantilla | `{process} · {cwd}` | Variables: `{process}` (programa en primer plano; vacío con la shell en su prompt), `{cwd}` (su directorio, con `~` para el inicio), `{title}` (el que pone el programa con OSC 0/2, o 1 si no hay otro) e `{index}` (posición desde 1). Los separadores que quedan en los extremos se quitan: en el prompt el defecto es solo la ruta (en el primero de cada pestaña, antes de entrar una orden, se ve el título de la shell si pone uno). Con un programa en marcha que pone su título y sin `{title}` en el formato, se ve ese título (con oh-my-zsh, la línea entera). Una `{palabra}` desconocida avisa ([H8.4](specs/H8.4-tab-titles/spec.md)) |

### Barra lateral de ventanas

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `sidebar-position` | `left` \| `right` | `left` | Lado de la barra |
| `sidebar-visible` | booleano | `true` | Con `false`, la barra lateral no se ve ni ocupa sitio: pestañas y terminal llegan al borde izquierdo. `peek_sidebar` la sigue asomando, los atajos de ventanas funcionan igual y `toggle_sidebar` no hace nada. Se aplica al guardar, deslizándose con `sidebar-animation`; al volver a `true` recupera el ancho y si estaba replegada ([H9.8](specs/H9.8-hidden-sidebar/spec.md)) |
| `sidebar-width` | entero | `220` | Ancho en píxeles |
| `sidebar-icon-radius` | número de 0 a 12 | `4` | Radio de las esquinas, en puntos, del icono con la letra de cada ventana. Nunca pasa de la mitad del icono ([H8.11](specs/H8.11-bar-borders/spec.md)) |
| `sidebar-icon-border` | color | sin borde | Borde del icono de cada ventana, del grosor de `bar-border-width` ([H8.11](specs/H8.11-bar-borders/spec.md)) |
| `sidebar-animation` | duración | `150ms` | Lo que tarda la barra en replegarse o desplegarse (`toggle_sidebar`), de 0 a 2 s; `0` lo hace al momento. Se aplica al recargar ([H9.2](specs/H9.2-sidebar-collapse/spec.md)) |
| `sidebar-show-cwd` | booleano | `true` | Mostrar directorio en cada entrada |

### Shell

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `shell` | ruta | `$SHELL` o `/bin/zsh` | Programa a ejecutar |
| `shell-args` | lista | `-l` | Argumentos |
| `shell-integration` | `auto` \| `zsh` \| `none` | `auto` | Si una sesión nueva carga la integración de zsh: `auto` cuando el ejecutable de la shell se llama `zsh`, `zsh` aunque se llame de otra forma, `none` nunca. Con `none` se puede cargar a mano desde el `.zshrc` con `$BAMBOO_RESOURCES`, que llega a todas las sesiones. Se aplica al guardar. Ver [integracion-zsh.md](integracion-zsh.md#modo-manual) ([H10.6](specs/H10.6-shell-integration-control/spec.md)) |
| `working-directory` | `inherit` \| `home` \| ruta | `inherit` | Dónde empieza la shell de una pestaña nueva: `inherit` es el directorio de la pestaña activa (el último `OSC 7` local; si no hay, el de su shell según el sistema), `home` es `$HOME` y una ruta empieza por `/` o `~`. Una ventana nueva de la barra lateral y la primera pestaña no heredan: empiezan donde se lanzó Bamboo, o en `$HOME` si fue desde el Finder o el Dock (`/`). Si la carpeta no existe, `$HOME`. Se aplica al guardar ([H10.3](specs/H10.3-inherit-directory/spec.md)) |
| `macos-option-as-alt` | `true` \| `left` \| `right` \| `false` | `false` | `option` como Meta; con `false` compone caracteres especiales |

### Historial y memoria

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `scrollback-lines` | entero de 0 a 1 000 000 | `10000` | Líneas de historial de la pantalla principal; las más antiguas se descartan primero y `0` no guarda ninguna. Solo se guarda lo que se escribe: un número alto no reserva memoria. Bajarlo descarta de inmediato las más antiguas que sobran. Se aplica al guardar |
| `scrollback-limit` | tamaño de 0 a `4GB` | `10MB` | Tope en memoria del historial. Es un entero con una unidad opcional (`B`, `KB`, `MB` o `GB`, sin distinguir mayúsculas; sin unidad son bytes; 1 KB = 1024 bytes). El historial se guarda comprimido, así que en 10 MB caben varias veces esos bytes en texto (10 000 líneas de 200 columnas ocupan unos 2 a 4 MB). Manda el menor de este tope y `scrollback-lines`; este libera bloques de 128 líneas, así que puede dejar el historial hasta un bloque por debajo. Con menos de unos 200 KB el historial no llega a comprimirse. `0` no guarda ninguna. Bajarlo descarta de inmediato lo que sobra. Se aplica al guardar |
| `paste-warn-lines` | entero de 0 a 1 000 000 | `2` | Desde cuántas líneas se pide confirmación antes de pegar. Solo se pide si el programa no activó el pegado entre corchetes (`?2004`); `0` no pregunta nunca |

### Atajos

| Clave | Tipo | Descripción |
|---|---|---|
| `keybind` | `atajo=acción`, `atajo=unbind` o `clear` (repetible) | Ver [atajos.md](atajos.md). Redefine, desactiva o quita atajos; `atajo=send_text:<texto>` escribe texto en el shell (con escapes `\xNN`, `\n`, `\r`, `\t`, `\\`, ver [Enviar texto](atajos.md#enviar-texto)); se aplica al guardar |
| `notice-duration` | duración de `0` a `10s` (`ms` o `s`; sin unidad, milisegundos), defecto `500ms` | Lo que dura un aviso breve abajo a la derecha de la ventana («Copied»). `0` no muestra ninguno; el de una secuencia de atajos pendiente se ve igual. Ver [atajos.md](atajos.md#avisos). Se aplica al guardar |
| `keybind-sequence-timeout` | duración de `0` a `60s` (`ms` o `s`; sin unidad, milisegundos), defecto `1000ms` | Espera máxima entre pasos de una secuencia de atajos; `0` espera sin límite. Si se agota, las teclas pulsadas van al programa. Se aplica al guardar |

## Diagnóstico

Bamboo escribe su registro en `~/Library/Logs/Bamboo/bamboo.log` (Console.app lo lista en *Informes de registro*) y, si se abrió desde una terminal, también en ella. Al arrancar, el registro anterior pasa a `bamboo.previous.log`, así que el de una sesión que falló sigue ahí al volver a abrir. Cada archivo se corta en 10 MB. Un `panic` queda escrito con su mensaje y la línea del código. Ningún nivel registra lo que se escribe en la terminal ni lo que muestran los programas ([H12.4](specs/H12.4-diagnostics/spec.md)).

Qué se registra lo eligen la clave `log-level` o la variable `BAMBOO_LOG`, que gana sobre la clave. Las dos aceptan:

| Valor | Qué registra |
|---|---|
| `info` (por defecto) | Arranque, fuentes, GPU, avisos y errores |
| `debug`, `trace` | Todo, con más detalle; `warn`, `error` u `off`, menos |
| `bamboo_term::unsupported=debug` | Además, las secuencias que Bamboo ignora ([integración con zsh](integracion-zsh.md)) |
| `bamboo_app::latency=debug` | Además, la latencia de tecleo ([rendimiento](rendimiento.md)) |
| `warn,bamboo_app::latency=debug` | Varios, separados por comas |

Abriendo Bamboo con Spotlight o desde el Dock no llegan las variables de la shell: basta con `log-level` en `bamboo.conf`, que cambia el registro en cuanto se guarda. Desde una terminal: `BAMBOO_LOG=debug bamboo`. Un valor que no se entiende se avisa y deja `info`. `RUST_LOG` no se lee.

## Comandos de línea

| Comando | Función |
|---|---|
| `bamboo +show-config [--default]` | Imprime la configuración efectiva, o una plantilla comentada con los defaults |
| `bamboo +validate-config [RUTA]` | Valida el archivo en uso, o `RUTA`, e informa de cada error como `RUTA:LÍNEA: mensaje`. Código 0 sin errores, 1 con errores y 2 si se usa mal |
| `bamboo +list-fonts` | Lista las familias disponibles |
| `bamboo +list-actions` | Lista las acciones asignables a atajos, con lo que hacen |
| `bamboo +list-keybinds [--default]` | Lista los atajos activos (los de por defecto con las líneas `keybind` del archivo), o solo los de por defecto. Ver [atajos.md](atajos.md#listar-acciones-y-atajos) |

## Aplicación de cambios

Al recargar se compara la configuración nueva con la anterior y solo se actualiza lo que cambió. El atlas de glifos solo se regenera si cambia `font-size`; los colores, la paleta, el padding y el cursor no lo tocan. Un ejemplo completo está en [ejemplos/bamboo.conf](ejemplos/bamboo.conf).

## Recarga en caliente

Con Bamboo abierto, guardar el archivo aplica los cambios sin reiniciar, en unos 60 ms (se esperan 50 ms sin cambios nuevos para agrupar los eventos de un guardado).

- **Qué se aplica:** todas las claves que Bamboo aplica hoy (`font-size`, `background`, `foreground`, `cursor-color`, `palette`, `window-padding-x`, `window-padding-y`, `cursor-style`, `cursor-blink`, `cursor-blink-style`, `background-opacity`, `background-blur`, `scrollback-lines`, `scrollback-limit`, `selection-background`, `search-background`, `search-current-background` y `paste-warn-lines`). Ninguna necesita reinicio. `bamboo +show-config --default` indica en cada clave si se aplica al guardar.
- **La ventana no cambia de tamaño:** con otra fuente o padding, la cuadrícula gana o pierde filas y columnas, como al cambiar de pantalla.
- **El cursor:** `cursor-style` y `cursor-blink` son el estilo por defecto. Si un programa cambió el cursor con `DECSCUSR` (por ejemplo, `vim`), se respeta hasta que pida el valor por defecto.
- **Los errores no paran la recarga:** una línea inválida se registra con su número y el resto se aplica. Una clave que desaparece del archivo vuelve a su valor por defecto.
- **Si el archivo no se puede leer o desaparece** (un editor que guarda escribiendo un archivo nuevo y renombrándolo lo hace un instante, o se borró), se conserva la configuración que había y se registra un aviso.
- **Qué ubicaciones se vigilan:** el directorio de cada una de las tres del [orden de búsqueda](#ubicación) que exista al arrancar, y solo cuentan los archivos con esos nombres. Funciona con editores que guardan de forma atómica y crear el archivo con Bamboo abierto cuenta.
- **Limitación:** si un directorio no existía al arrancar (por ejemplo `~/.config/bamboo/`), no se vigila hasta reiniciar. Mientras tanto se puede recargar con `SIGUSR2`.
- **Recarga a mano:** `kill -USR2 $(pgrep -x bamboo)` recarga al momento, sin esperar los 50 ms. Sirve cuando la vigilancia no llega.

## Errores

Una línea con un error se salta y el resto del archivo se aplica, al arrancar y al recargar. Desde [H9.1](specs/H9.1-window-list/spec.md) la ventana no dibuja su título (la barra de pestañas ocupa su sitio), así que el error se ve de dos maneras:

- **En el registro**, con `RUTA:LÍNEA`.
- **Con `bamboo +validate-config`**, que no abre ventana: cada error sale por la salida de errores como `RUTA:LÍNEA: mensaje` y el veredicto (`RUTA: valid` o `RUTA: 2 errors`) por la salida estándar. Sirve en scripts: el código de salida es 0 sin errores y 1 con ellos.

Cada mensaje dice qué clave falla y qué acepta, con el mismo texto de la plantilla (`bamboo +show-config --default`):

```
/home/yo/.config/bamboo/bamboo.conf:3: `font-size` expects a number from 4 to 128, found `big`
/home/yo/.config/bamboo/bamboo.conf:7: `cursor-style` expects block, bar or underline, found `line`
```

Una clave que se parece a una real propone la correcta (``unknown key `font-sze`; did you mean `font-size`?``) y una línea con `:` en lugar de `=` lo dice. Las claves de esta página que Bamboo aún no aplica (como `shell`) no avisan, tampoco en `+validate-config`.

## Temas e include

### `include`

`include = ruta` lee otro archivo en el punto donde está la línea, como si sus líneas estuvieran ahí.

```
background = #000000
include = colores.conf     # puede cambiar el fondo de arriba
foreground = #ffffff       # y esto gana a lo que dijera colores.conf
```

- **La ruta** es relativa al **directorio del archivo que tiene el `include`**, no al directorio de trabajo: un `include = ../comun.conf` dentro de `temas/mio.conf` busca en el directorio de `temas/`. Una ruta absoluta se usa tal cual y `~/` es tu directorio personal.
- **Lo último gana.** Las claves repetibles (`palette`, `font-family`) se acumulan a través de los archivos, y `clave =` sin valor restablece el valor por defecto también dentro de un archivo incluido.
- **Ciclos y límites.** Un archivo que se incluye a sí mismo, directa o indirectamente, avisa con la cadena (`include cycle: a.conf -> b.conf -> a.conf`) y ese `include` se salta. Como respaldo, se leen como mucho 10 archivos anidados y 64 en total.
- **Errores.** Un `include` de un archivo que no existe o no se puede leer avisa en su línea y el resto se aplica. Un error dentro del archivo incluido sale con **su** archivo y su línea (`/ruta/colores.conf:3: …`).
- **Recarga en caliente.** Guardar cualquier archivo incluido recarga la configuración, igual que el principal. Añadir o quitar un `include` cambia lo que se vigila en la recarga siguiente. Como en el principal, un directorio que no existía al arrancar no se vigila hasta reiniciar (o `kill -USR2`).

### `theme`

`theme = nombre` elige un tema que viene con Bamboo:

| Tema | Fondo | Texto |
|---|---|---|
| `tokyo-night` | `#1a1b26` | `#c0caf5` | 
| `dracula` | `#282a36` | `#f8f8f2` |
| `gruvbox-dark` | `#282828` | `#ebdbb2` |
| `solarized-dark` | `#002b36` | `#839496` |

Cada tema fija `background`, `foreground`, `cursor-color` y las 16 primeras entradas de `palette`. `tokyo-night` es el aspecto de Bamboo sin configuración.

- **El tema es la base del archivo.** Se aplica antes que las demás líneas del archivo donde aparece, esté donde esté la línea `theme`. Lo que escribes tú (`background = …`) gana siempre, vaya antes o después de él. Si `theme` aparece varias veces, vale la última; `theme =` sin valor lo quita.
- **Un nombre o una ruta.** Si el valor contiene `/`, empieza por `~` o termina en `.conf` es una ruta (relativa al archivo, como un `include`); si no, es el nombre de un tema de Bamboo. Un nombre desconocido avisa con la lista de los que hay y propone el que se parece (`unknown theme `tokio-night`; did you mean `tokyo-night`?`).
- **Un tema propio** es un archivo `.conf` normal con esas mismas claves: [ejemplos/tema.conf](ejemplos/tema.conf). Se usa con `theme = ~/temas/mio.conf`.
- **Un tema no puede elegir otro tema**, pero sí usar `include`.
- No hay una carpeta de temas del usuario: un tema propio se da por ruta.

## Transparencia

```
background-opacity = 0.8
background-blur = 30
```

`background-opacity` hace translúcido el **fondo por defecto**: las celdas vacías, el margen (`window-padding-*`) y el resto de la ventana. Se queda **opaco** lo que importa para leer:

- el texto, los subrayados y los tachados;
- las celdas con un fondo que eligió un programa (la barra de estado de `vim`, la selección de `htop`, `\e[41m`, `\e[48;5;N m` y `\e[48;2;R;G;B m`);
- las celdas en vídeo inverso y el cursor.

La opacidad es la misma en toda la ventana: el velo lo pone el color de la ventana, que cubre la barra y el contenido, y Bamboo no añade otro encima. Con `0.8` se ve el 80 % del fondo en las dos partes y no hay corte entre ellas (antes de H4.7 el contenido llevaba dos velos y se veía como 0,96; quien quiera aquel aspecto solo tiene que subir un poco el valor).

La **barra de título** y los botones de la ventana forman parte del fondo: la barra es transparente y toma el color de `background` y la opacidad, y el desenfoque la cubre. Desde [H9.1](specs/H9.1-window-list/spec.md) el contenido se dibuja también debajo (la barra de pestañas ocupa su sitio) y el texto del título no se ve. Con la pantalla invertida (`CSI ? 5 h`) la barra sigue el `background` de la configuración y el fondo por defecto pasa a ser el color del texto, y es ese el que se vuelve translúcido (mientras dure, el contenido puede verse más opaco que la barra).

- **Con `background-opacity = 1`** (el defecto) la ventana es opaca, igual que sin esta clave, y no cuesta nada. La ventana solo se vuelve transparente con una opacidad menor que 1, y cruzar el 1 se aplica en caliente.
- **`background-blur`** lo dibuja el sistema, no Bamboo, y solo se ve si el fondo deja pasar algo: con `background-opacity = 1` no se nota. Acepta `true` (intensidad 20), `false` o `0` (sin desenfoque) y un entero hasta 100. Intensidades altas pueden dar un renderizado extraño y gastar más de la GPU del sistema; Ghostty avisa de lo mismo.
- **`OSC 11`** sigue respondiendo el color de `background` tal cual: los programas deciden si el fondo es claro u oscuro por el color, y la opacidad no es parte de él.
- Ambas se pueden poner en un tema o en un archivo incluido, y se aplican al guardar.
- Bamboo no admite todavía los valores `macos-glass-regular` y `macos-glass-clear` que acepta `background-blur` en Ghostty.

## Estilo del parpadeo

```
cursor-blink-style = expand
```

- **`blink`** (el defecto) enciende y apaga el cursor cada 530 ms.
- **`expand`** hace que, en cada cambio de fase, el cursor se encoja hasta desaparecer desde su centro y vuelva a crecer, en una transición suave de 150 ms. Con el bloque y la barra se anima el alto; con el subrayado, el ancho. El resto de la fase el cursor queda quieto.
- **Qué cuesta `expand`:** en macOS, nada: en reposo el parpadeo lo anima Core Animation con los dos estilos, sin que Bamboo dibuje frames ([H12.6](specs/H12.6-cursor-layer/spec.md)). En Linux, mientras el cursor parpadea con la ventana con foco, Bamboo dibuja unos 17 frames por segundo durante las transiciones: ≈ 3 % de un núcleo, frente a ≈ 0,3 % de `blink`, con la misma memoria. Sin foco, con el cursor oculto o fijo, el coste es cero.
- **Sin parpadeo no se anima nada:** con `cursor-blink = false`, o con un cursor fijo que pide un programa (`DECSCUSR`), el estilo no tiene efecto. El estilo solo se elige aquí: un programa cambia la forma y si parpadea, no el estilo.
- **Al guardar el archivo** el cursor vuelve a tamaño completo y el parpadeo se reinicia con el estilo nuevo.

