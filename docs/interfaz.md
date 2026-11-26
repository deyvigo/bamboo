# Interfaz

## Disposición por defecto

Con `sidebar-position = left`:

```
┌─────────────┬──────────────────────────────────────────────────────┐
│  VENTANAS   │ [ zsh ~/dev ] [ nvim main.rs ] [ cargo run ]  [+]    │
│ ● dev       ├──────────────────────────────────────────────────────┤
│   uTrr      │                                                      │
│   servidor  │   área de terminal de la pestaña activa              │
│   logs      │                                                      │
│ [+ nueva]   │                                                      │
└─────────────┴──────────────────────────────────────────────────────┘
```

Con `sidebar-position = right` la disposición se dibuja en espejo. Con la barra oculta, pestañas y terminal ocupan todo el ancho.

## Barra de pestañas

> **Hoy** ([H8.1](specs/H8.1-open-tabs/spec.md)): la barra se ve siempre, arriba y a todo el ancho, con 32 pt de alto (nunca menos que una celda). Cada pestaña tiene el mismo ancho (entre `tab-min-width`, 12 por defecto, y 24 celdas) y muestra su título: como en Ghostty: en el primer prompt de una pestaña, el título que pone la shell si pone alguno (`deyvigo@Macbook-Air:~`); en los siguientes, `tab-title-format` (`{process} · {cwd}`, que ahí es solo `~/dev/uTrr`); con un programa en marcha, el título que pone con OSC 0/2 (con oh-my-zsh, la línea entera: `caffeinate -d`) o, si no pone ninguno, el formato (`sleep · ~/dev/uTrr`), que se recalcula 100 ms después de cada salida de la pestaña, también en segundo plano ([H8.4](specs/H8.4-tab-titles/spec.md)); la activa tiene los colores del terminal y las demás un fondo un poco más claro (u oscuro) con el texto atenuado. `cmd+t` o el `+` abren una pestaña al final y un clic en una pestaña la activa. `cmd+shift+]` y `cmd+shift+[` recorren las pestañas dando la vuelta y `cmd+1` … `cmd+9` van a una por su número ([H8.3](specs/H8.3-switch-tabs/spec.md)). `cmd+w` cierra la activa (preguntando si hay un programa en primer plano, [H8.2](specs/H8.2-close-tabs/spec.md)) y se activa la de su derecha, o la de su izquierda si era la última. Al terminar la shell de una pestaña se cierra esa pestaña, y con la última la ventana. Un doble clic en una pestaña o `cmd+shift+r` abren su nombre para editarlo en la propia barra, con cursor; `enter` o un clic fuera lo guardan, `escape` lo cancela, y un nombre vacío devuelve el título automático. Un nombre manual no cambia con OSC ni con `tab-title-format`. Arrastrar una pestaña por la barra la cambia de sitio ([H8.5](specs/H8.5-rename-reorder-tabs/spec.md)). Una pestaña en segundo plano que escribe algo (también el prompt al terminar un comando) se marca con una línea de 2 pt a lo largo de toda la pestaña, en el borde inferior de la barra, del color de `tab-activity-color` (el azul de la paleta por defecto); la marca se quita al abrirla. Lo que escribe en los 300 ms siguientes a dejarla no cuenta ([H8.6](specs/H8.6-tab-activity/spec.md)). Con más pestañas de las que caben a `tab-min-width`, la barra muestra ` ‹ ` y ` › ` a los lados (atenuadas cuando no hay más hacia su lado) y el `+` detrás; un clic en una flecha, la rueda o el trackpad sobre la barra la desplazan de pestaña en pestaña sin cambiar la activa, y activar una pestaña (clic, atajos, abrir o cerrar) la desplaza lo justo para que se vea ([H8.7](specs/H8.7-many-tabs/spec.md)).

- Altura configurable (`tab-bar-height`).
- Cada pestaña muestra un título (OSC 0/2, o proceso + directorio según `tab-title-format`), un indicador de actividad y un botón de cerrar según `tab-show-close-button`.
- Botón `+` para nueva pestaña.
- Arrastrar para reordenar; doble clic para renombrar.

## Barra lateral de ventanas

Cada entrada es una **ventana** (espacio de trabajo) que agrupa sus propias pestañas. Cambiar de entrada cambia el conjunto de pestañas mostrado arriba.

- **Posición**: izquierda por defecto. Se cambia con `sidebar-position = left|right` o en caliente con la acción `move_sidebar`.
- **Desplegable con atajo**: `toggle_sidebar` (por defecto `cmd+shift+b`, redefinible). También con botón o arrastrando el borde.
- **Contenido de cada entrada**: nombre, directorio actual y estado (actividad, comando en ejecución, código de salida del último comando).
- **Ancho**: `sidebar-width`; redimensionable arrastrando el borde y recordado entre sesiones.
- **Animación**: `sidebar-animation` (`0` la desactiva). El terminal se redimensiona **una sola vez** al terminar la animación; no hay reflow por frame.
- **Foco**: al mostrar u ocultar la barra, el foco de teclado permanece en el terminal.
- **Asomar**: `peek_sidebar` mantenido pulsado muestra la barra superpuesta sin redimensionar el terminal; desaparece al soltar o al elegir una ventana.
- **Gestión**: crear, renombrar, reordenar y cerrar ventanas con botón `+`, menú contextual y atajos (`new_workspace`, `next_workspace`, `previous_workspace`, `goto_workspace:N`).

## Estado persistente

Con `window-save-state = always`, al reabrir uTrr se restauran ventanas, pestañas, directorios, visibilidad, lado y ancho de la barra lateral.
