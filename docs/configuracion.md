# Configuración

uTrr se configura con un archivo de texto `.conf`.

## Ubicación

En orden de prioridad:

1. `$UTRR_CONFIG`
2. `$XDG_CONFIG_HOME/utrr/utrr.conf`
3. `~/.config/utrr/utrr.conf`

Se usa el primero que exista. Si `$UTRR_CONFIG` apunta a un archivo que no existe se avisa y se siguen buscando los demás. Sin archivo, uTrr arranca con los valores por defecto.

### Qué se aplica hoy

El archivo se lee al arrancar (la recarga en caliente es H4.2). De las claves de abajo se aplican `font-size`, `background`, `foreground`, `cursor-color`, `palette`, `window-padding-x`, `window-padding-y`, `cursor-style` y `cursor-blink`. `font-family` se lee y se valida, pero no elige la fuente hasta el incremento 5. El resto se acepta y se ignora.

## Sintaxis

- `clave = valor`, una por línea. Se ignoran los espacios alrededor de `=`.
- Un comentario empieza con `#` al principio de la línea, o con un `#` precedido de un espacio y seguido de otro espacio o del final de la línea. Así `#1a1b26` es un color y `# nota` es un comentario.
- Las claves repetibles (`keybind`, `font-family`, `palette`) se acumulan en orden.
- `clave =` (vacío) restablece el valor por defecto.
- `include = ruta.conf` carga otro archivo (útil para temas).
- Los errores **no abortan** el arranque: la línea inválida se registra con su número (el aviso en la interfaz llega en H4.3) y el resto del archivo se aplica.
- Las claves de esta página que uTrr aún no aplica se ignoran sin aviso.
- **Recarga en caliente** al guardar el archivo y con la acción `reload_config`.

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

Al recargar se compara la configuración nueva con la anterior y solo se actualiza lo que cambió. Por ejemplo, el atlas de glifos solo se regenera si cambia algo tipográfico. Un ejemplo completo está en [ejemplos/utrr.conf](ejemplos/utrr.conf).
