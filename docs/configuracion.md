# Configuración

uTrr se configura con un archivo de texto `.conf`.

## Ubicación

En orden de prioridad:

1. `$UTRR_CONFIG`
2. `$XDG_CONFIG_HOME/utrr/utrr.conf`
3. `~/.config/utrr/utrr.conf`

Se usa el primero que exista. Si `$UTRR_CONFIG` apunta a un archivo que no existe se avisa y se siguen buscando los demás. Sin archivo, uTrr arranca con los valores por defecto.

### Qué se aplica hoy

El archivo se lee al arrancar y de nuevo cada vez que se guarda (ver [Recarga en caliente](#recarga-en-caliente)). De las claves de abajo se aplican `font-size`, `background`, `foreground`, `cursor-color`, `palette`, `window-padding-x`, `window-padding-y`, `cursor-style` y `cursor-blink`. `font-family` se lee y se valida, pero no elige la fuente hasta el incremento 5. El resto se acepta y se ignora.

## Sintaxis

- `clave = valor`, una por línea. Se ignoran los espacios alrededor de `=`.
- Un comentario empieza con `#` al principio de la línea, o con un `#` precedido de un espacio y seguido de otro espacio o del final de la línea. Así `#1a1b26` es un color y `# nota` es un comentario.
- Las claves repetibles (`keybind`, `font-family`, `palette`) se acumulan en orden.
- `clave =` (vacío) restablece el valor por defecto.
- `include = ruta.conf` carga otro archivo (útil para temas).
- Los errores **no abortan** el arranque: la línea inválida se registra con su número (el aviso en la interfaz llega en H4.3) y el resto del archivo se aplica.
- Las claves de esta página que uTrr aún no aplica se ignoran sin aviso.
- **Recarga en caliente** al guardar el archivo y, desde fuera, con `SIGUSR2`. La acción `reload_config` y su atajo llegan con el incremento 7.

## Referencia de claves

### Fuente

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `font-family` | texto (repetible) | fuente monoespaciada del sistema | Familia principal; las siguientes son fallback |
| `font-size` | número | `14` | Tamaño en puntos |
| `font-weight` | enum | `regular` | Peso del texto normal |
| `font-weight-bold` | enum | `bold` | Peso del texto en negrita |
| `font-features` | lista | `calt, liga` | Características OpenType; prefijo `-` desactiva (`-liga`) |
| `font-ligatures-cursor` | `break` \| `keep` | `break` | Romper la ligadura bajo el cursor |
| `line-height` | número | `1.0` | Multiplicador de altura de línea |
| `letter-spacing` | número | `0` | Espaciado adicional en píxeles |

### Colores y tema

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `theme` | nombre o ruta | — | Tema incluido o archivo |
| `background` | color `#rrggbb` | oscuro | Fondo |
| `foreground` | color | claro | Texto |
| `cursor-color` | color | = `foreground` | Cursor |
| `selection-background` | color | — | Fondo de la selección |
| `palette` | `N=#rrggbb` (repetible) | paleta estándar | Colores 0–255 |
| `background-opacity` | 0.0–1.0 | `1.0` | Transparencia del fondo |
| `background-blur` | entero | `0` | Desenfoque tras la ventana |

### Cursor

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `cursor-style` | `block` \| `bar` \| `underline` | `block` | Forma inicial |
| `cursor-blink` | booleano | `true` | Parpadeo |

### Ventana

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `window-padding-x` | entero | `8` | Margen horizontal |
| `window-padding-y` | entero | `6` | Margen vertical |
| `window-save-state` | `always` \| `never` | `always` | Restaurar ventanas al reabrir |

### Pestañas

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `tab-bar-height` | entero | `32` | Altura de la barra |
| `tab-show-close-button` | `always` \| `hover` \| `never` | `hover` | Botón de cerrar |
| `tab-title-format` | plantilla | `{process} · {cwd}` | Variables: `{process}`, `{cwd}`, `{title}`, `{index}` |

### Barra lateral de ventanas

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `sidebar-position` | `left` \| `right` | `left` | Lado de la barra |
| `sidebar-visible` | booleano | `true` | Estado inicial |
| `sidebar-width` | entero | `220` | Ancho en píxeles |
| `sidebar-animation` | duración | `150ms` | `0` desactiva la animación |
| `sidebar-show-cwd` | booleano | `true` | Mostrar directorio en cada entrada |

### Shell

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `shell` | ruta | `$SHELL` o `/bin/zsh` | Programa a ejecutar |
| `shell-args` | lista | `-l` | Argumentos |
| `shell-integration` | `auto` \| `zsh` \| `none` | `auto` | Ver [integracion-zsh.md](integracion-zsh.md) |
| `working-directory` | `inherit` \| `home` \| ruta | `inherit` | Directorio de nuevas sesiones |
| `macos-option-as-alt` | `true` \| `left` \| `right` \| `false` | `false` | `option` como Meta; con `false` compone caracteres especiales |

### Historial y memoria

| Clave | Tipo | Defecto | Descripción |
|---|---|---|---|
| `scrollback-lines` | entero | `10000` | Líneas de historial |
| `scrollback-limit` | tamaño | `10MB` | Tope en bytes por sesión |

### Atajos

| Clave | Tipo | Descripción |
|---|---|---|
| `keybind` | `atajo=acción` (repetible) | Ver [atajos.md](atajos.md) |
| `keybind-sequence-timeout` | duración, defecto `1000ms` | Espera máxima entre pasos de una secuencia |

## Comandos de línea

| Comando | Función |
|---|---|
| `utrr +show-config [--default]` | Imprime la configuración efectiva, o una plantilla comentada con los defaults |
| `utrr +validate-config` | Valida el archivo e informa de errores con número de línea |
| `utrr +list-fonts` | Lista las familias disponibles |
| `utrr +list-actions` | Lista las acciones asignables a atajos |
| `utrr +list-keybinds` | Lista los atajos activos |

## Aplicación de cambios

Al recargar se compara la configuración nueva con la anterior y solo se actualiza lo que cambió. El atlas de glifos solo se regenera si cambia `font-size`; los colores, la paleta, el padding y el cursor no lo tocan. Un ejemplo completo está en [ejemplos/utrr.conf](ejemplos/utrr.conf).

## Recarga en caliente

Con uTrr abierto, guardar el archivo aplica los cambios sin reiniciar, en unos 60 ms (se esperan 50 ms sin cambios nuevos para agrupar los eventos de un guardado).

- **Qué se aplica:** todas las claves que uTrr aplica hoy (`font-size`, `background`, `foreground`, `cursor-color`, `palette`, `window-padding-x`, `window-padding-y`, `cursor-style` y `cursor-blink`). Ninguna necesita reinicio. `utrr +show-config --default` indica en cada clave si se aplica al guardar.
- **La ventana no cambia de tamaño:** con otra fuente o padding, la cuadrícula gana o pierde filas y columnas, como al cambiar de pantalla.
- **El cursor:** `cursor-style` y `cursor-blink` son el estilo por defecto. Si un programa cambió el cursor con `DECSCUSR` (por ejemplo, `vim`), se respeta hasta que pida el valor por defecto.
- **Los errores no paran la recarga:** una línea inválida se registra con su número y el resto se aplica. Una clave que desaparece del archivo vuelve a su valor por defecto.
- **Si el archivo no se puede leer o desaparece** (un editor que guarda escribiendo un archivo nuevo y renombrándolo lo hace un instante, o se borró), se conserva la configuración que había y se registra un aviso.
- **Qué ubicaciones se vigilan:** el directorio de cada una de las tres del [orden de búsqueda](#ubicación) que exista al arrancar, y solo cuentan los archivos con esos nombres. Funciona con editores que guardan de forma atómica y crear el archivo con uTrr abierto cuenta.
- **Limitación:** si un directorio no existía al arrancar (por ejemplo `~/.config/utrr/`), no se vigila hasta reiniciar. Mientras tanto se puede recargar con `SIGUSR2`.
- **Recarga a mano:** `kill -USR2 $(pgrep -x utrr)` recarga al momento, sin esperar los 50 ms. Sirve cuando la vigilancia no llega.
