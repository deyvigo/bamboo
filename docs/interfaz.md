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

> **Hoy** ([H8.1](specs/H8.1-open-tabs/spec.md)): la barra se ve siempre, arriba y a todo el ancho, con 36 pt de alto (nunca menos que una celda); la zona de pestañas, las pestañas y el círculo del `+` quedan a 4 pt del borde de arriba y del de abajo. Las pestañas ocupan siempre todo el ancho, con el mismo ancho cada una: una sola lo ocupa entero y las demás lo reparten hasta `tab-min-width` (12 celdas por defecto). Cada una muestra su título, como en Ghostty: en el primer prompt de una pestaña, el título que pone la shell si pone alguno (`deyvigo@Macbook-Air:~`); en los siguientes, `tab-title-format` (`{process} · {cwd}`, que ahí es solo `~/dev/uTrr`); con un programa en marcha, el título que pone con OSC 0/2 (con oh-my-zsh, la línea entera: `caffeinate -d`) o, si no pone ninguno, el formato (`sleep · ~/dev/uTrr`), que se recalcula 100 ms después de cada salida de la pestaña, también en segundo plano ([H8.4](specs/H8.4-tab-titles/spec.md)); las pestañas son rectángulos con las esquinas redondeadas (6 pt de radio, como las entradas de la barra lateral, [H9.1](specs/H9.1-window-list/spec.md)); la activa tiene el color de fondo del terminal y un borde de 1 pt (la zona de pestañas tiene las mismas esquinas; con `background-opacity`, esa zona, la activa incluida, es la mitad de transparente que el terminal; su color, el del borde y su opacidad se configuran con `tab-bar-background`, `tab-bar-border` y `tab-bar-opacity`), y las demás no tienen ni fondo ni borde, solo el título atenuado (al pasar el ratón muestran el mismo borde). El título de la ventana (que no se dibuja, pero usa el sistema, por ejemplo en Mission Control) es el de la pestaña activa. Los errores de configuración se ven con `utrr +validate-config`. El título de cada pestaña, como el texto de la barra lateral, es un 85 % de `font-size` más 1 pt; el atajo, algo mayor. Ese tamaño sale de la configuración: `cmd +` y `cmd -` cambian solo el texto del terminal, no el de las barras ([H9.1](specs/H9.1-window-list/spec.md)). El título va centrado, a su derecha el atajo que lleva a la pestaña (`⌘1` … `⌘9`, según los atajos configurados) y, al pasar el ratón, a su izquierda una `×` que la cierra y que, con el puntero encima, se rodea de un aro (con la misma confirmación que `cmd+w`) ([H8.8](specs/H8.8-tab-bar-style/spec.md)). `cmd+t` o el `+` (en un círculo aparte, fuera de la zona de pestañas), siempre a la derecha del todo, abren una pestaña al final y un clic en una pestaña la activa. `cmd+shift+]` y `cmd+shift+[` recorren las pestañas dando la vuelta y `cmd+1` … `cmd+9` van a una por su número ([H8.3](specs/H8.3-switch-tabs/spec.md)). `cmd+w` cierra la activa (preguntando si hay un programa en primer plano, [H8.2](specs/H8.2-close-tabs/spec.md)) y se activa la de su derecha, o la de su izquierda si era la última. Al terminar la shell de una pestaña se cierra esa pestaña, y con la última la ventana. Un doble clic en una pestaña o `cmd+shift+r` abren su nombre para editarlo en la propia barra, con cursor; `enter` o un clic fuera lo guardan, `escape` lo cancela, y un nombre vacío devuelve el título automático. Un nombre manual no cambia con OSC ni con `tab-title-format`. Arrastrar una pestaña por la barra la cambia de sitio ([H8.5](specs/H8.5-rename-reorder-tabs/spec.md)). Al abrir, cerrar o mover una pestaña, las pestañas se deslizan a su sitio en 180 ms: la nueva crece desde su centro y la cerrada encoge hasta desaparecer ([H8.8](specs/H8.8-tab-bar-style/spec.md)). Una pestaña en segundo plano que escribe algo (también el prompt al terminar un comando) se marca con una línea de 2 pt a lo largo de toda la pestaña, en el borde inferior de la barra, del color de `tab-activity-color` (el azul de la paleta por defecto); la marca se quita al abrirla. Lo que escribe en los 300 ms siguientes a dejarla no cuenta ([H8.6](specs/H8.6-tab-activity/spec.md)). Con más pestañas de las que caben a `tab-min-width`, la barra se desplaza con suavidad: las pestañas que salen por un borde se apilan en él, una debajo de otra sin asomar, y la siguiente se desliza por encima; la activa se queda fija y pegada al borde, sin moverse, y las demás se paran en su otro extremo y se apilan ahí. La rueda desplaza una pestaña por paso, el trackpad lo que recorre el gesto y un clic en una pila una pestaña hacia ese lado, sin cambiar la activa; activar una pestaña (clic, atajos, abrir o cerrar) la desplaza lo justo para que esté en su sitio ([H8.7](specs/H8.7-many-tabs/spec.md), [H8.8](specs/H8.8-tab-bar-style/spec.md)).

- Altura configurable (`tab-bar-height`).
- Cada pestaña muestra un título (OSC 0/2, o proceso + directorio según `tab-title-format`), su atajo, un indicador de actividad y un botón de cerrar al pasar el ratón; `tab-show-close-button` lo configurará ([H8.9](historias/incremento-08-pestanas.md#h89-configurar-la-barra)).
- Botón `+` para nueva pestaña.
- Arrastrar para reordenar; doble clic para renombrar.

## Barra lateral de ventanas

Cada entrada es una **ventana** (espacio de trabajo) que agrupa sus propias pestañas. Cambiar de entrada cambia el conjunto de pestañas mostrado arriba.

> **Hoy** ([H9.1](specs/H9.1-window-list/spec.md)): la barra de pestañas ocupa el sitio de la barra de título (el texto del título no se dibuja) y los botones de la ventana quedan sobre la barra lateral; arrastrar desde un hueco vacío de arriba mueve la ventana. La barra lateral se ve siempre, a la izquierda y con 200 pt de ancho, separada del resto por una línea vertical de 1 pt del color del borde que va de arriba abajo; la barra de pestañas y el terminal empiezan a su derecha. Al arrancar hay una ventana; `cmd+n` o el botón `+` del pie abren otra con una pestaña y la muestran. Cada entrada es un rectángulo redondeado (6 pt de radio), tan alto como una pestaña, con, a la izquierda, un icono cuadrado redondeado (4 pt de radio) con la primera letra de la carpeta en mayúscula en el centro, y a su derecha solo la carpeta actual de su pestaña activa: `~`, `dev`, `ondesanmarcos`. El color del icono se elige al azar de una lista de 8 al abrir la ventana (nunca el mismo que la anterior) y no cambia; la letra es blanca, u oscura sobre los colores claros. La activa tiene el fondo del terminal y el borde de la pestaña activa; las demás, el color de la zona de pestañas y el texto atenuado, y el borde al pasar el ratón. Un clic en una entrada muestra sus pestañas. Las pestañas de las ventanas que no se ven siguen vivas (su shell corre y su título se actualiza); al cerrarse la última pestaña de una ventana, la ventana desaparece de la lista, y la aplicación termina solo con la última. Las entradas que no caben no se dibujan.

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
