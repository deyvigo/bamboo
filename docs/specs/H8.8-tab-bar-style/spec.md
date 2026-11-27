# Spec H8.8 — Estilo de la barra

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h88-estilo-de-la-barra)

**Estado: Verificada**

## Alcance
La barra de pestañas deja de ser una fila de celdas y se dibuja en píxeles: pestañas con las esquinas redondeadas, la activa con el borde resaltado, el título centrado con el atajo de la pestaña a su derecha y una `×` para cerrarla al pasar el ratón, y el `+` a la derecha del todo. Con muchas pestañas la barra se desplaza con suavidad: las que salen por un borde se apilan en él y la activa se queda fija en el borde. Sustituye las flechas ` ‹ ` ` › ` y el desplazamiento de pestaña en pestaña de [H8.7](../H8.7-many-tabs/spec.md).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `tab-bar-height` y `tab-show-close-button` en el `.conf` | [H8.9](../../historias/incremento-08-pestanas.md#h89-configurar-la-barra) |
| Fondo al pasar el ratón por una pestaña inactiva | No se hace: las inactivas no tienen fondo ni borde |
| Desplazar la barra al arrastrar una pestaña hasta un borde | No se hace (como en H8.7) |

## Requisitos
**Disposición (`bamboo-ui`)**
- **R1** `TabStrip::layout(count, active, StripBar, StripOptions { min_width, scroll })` coloca en **píxeles**: `StripBar` es el ancho de la barra, el ancho de una celda y la escala. Hay un margen de 6 pt a cada lado; el `+` (un círculo del alto de las pestañas —desde después de H9.4, un cuadrado redondeado como el botón `New Space`, con 6 pt de radio y el color de la zona de pestañas— y 2 pt de hueco antes, así que `StripBar` lleva también el alto de la barra) va pegado al margen derecho y las pestañas ocupan lo que queda a su izquierda.
- **R2** Todas las pestañas miden lo mismo y entre todas ocupan siempre todo el ancho: una sola lo ocupa entero y cada pestaña nueva lo reparte, hasta `tab-min-width`. Si caben todas, no hay desplazamiento. Si no, la fila de pestañas mide más que la barra y `scroll` (en píxeles, limitado a lo que sobra) dice cuánto se ha desplazado.
- **R3** **Pilas**: una pestaña que sale por un borde no desaparece: se queda en ese borde, debajo de la siguiente, que se desliza por encima; sin asomar (las inactivas no tienen fondo ni borde, así que unas astillas de 3 pt solo dejaban una franja vacía). En la pila de la izquierda queda delante la de mayor índice; en la de la derecha, la de menor. Cada pestaña sabe qué tramo de ella se ve (`visible`) y si está en una pila.
- **R4** **La activa fija**: la activa siempre está delante de las demás. Cuando el desplazamiento la saca por un borde se queda fija y pegada a ese borde, sin moverse. Las pestañas que llegan se detienen en su otro extremo, una encima de otra sin asomar, y la siguiente les pasa por encima. Las que estaban entre la activa y el borde quedan debajo de ella. Una primera versión la dejaba a una pila entera del borde y apilaba las demás debajo de ella, donde no se veían y quedaba un hueco.
- **R5** `hit(x)` devuelve lo que hay en un punto: `Tab(i)` en la parte que se ve de una pestaña; `Close(i)` en su `×` (la primera celda tras el relleno, si se ve entera); `ScrollLeft`/`ScrollRight` en una pestaña de una pila que se ve menos de la mitad y no es la activa; `NewTab` en el `+`.
- **R6** `scroll_showing(index)`: el desplazamiento más cercano al actual con el que la pestaña `index` está en su sitio, fuera de las pilas.

**Barra (`bamboo-render`)**
- **R7** La barra se dibuja con un pipeline propio en píxeles: rectángulos redondeados con borde (con antialiasing) y glifos del atlas en cualquier posición, recortados al tramo visible de su pestaña.
- **R8** Las pestañas ocupan el alto de la barra menos 2 pt arriba y abajo (todo el alto de la zona de pestañas), con los extremos del todo redondeados (radio de media altura, forma de píldora). Con `background-opacity`, toda la barra (la activa incluida) deja pasar la mitad de lo que deja el terminal, para que los extremos redondeados no desentonen. La activa tiene el color de fondo del terminal y un borde de 1 pt del color del texto al 40 %; las demás, ni fondo ni borde, salvo el mismo borde mientras el puntero está sobre ellas (no en una pila, donde se vería solo un trozo). El fondo de la barra (el tono de H8.1, con la opacidad de arriba) es también una píldora, justo del tamaño de las pestañas (del inicio de la primera al final de la última y de su mismo alto), así que sus extremos coinciden; alrededor se ve el terminal. El `+` va aparte, a la derecha: una forma dibujada (no un glifo), de la mitad del círculo que lo rodea, que es tan alto como la zona y tiene el borde de la activa (desde después de H9.4, un cuadrado redondeado con el color de la zona y sin borde, como el botón `New Space`).
- **R8b** **Configuración** (recarga en caliente): `tab-bar-background` (color de la zona), `tab-bar-border` (borde de la activa y aro de la `×`) y `tab-bar-opacity` (de 0 a 1). Con la ventana translúcida, `tab-bar-opacity` es la opacidad de la zona y de la activa; con la ventana opaca, cuánto del color de la zona se pone sobre el del terminal. Sin ellas, lo de R8.
- **R9** Dentro de cada pestaña, con el texto al 85 % del tamaño del terminal (los glifos del atlas reducidos con filtrado bilineal): el título centrado (atenuado en las inactivas, cortado con `…`, con media celda de aire a cada lado), su atajo a la derecha atenuado (el atajo va al tamaño del texto del terminal, más grande que el título; el `⌘` no es un glifo sino una forma dibujada, de 1,1 celdas de lado y 1,1 pt de trazo, apoyada en la línea base, porque las fuentes monoespaciadas no suelen tenerlo y la del sistema lo hace más ancho que una celda, así que se cortaba; los demás modificadores, `⌃⌥⇧`, son glifos en dos celdas; entre los modificadores y la tecla, 0,4 celdas) y, al pasar el ratón por ella, una `×` a la izquierda: un aspa dibujada (no un glifo), de 0,9 celdas de lado y 1,3 pt de trazo; con el puntero sobre ella, un aro (borde circular de 1 pt del color del borde) la rodea. Todo queda a 12 pt (el radio) de los extremos, para no tocar la curva del borde. Si no queda sitio para 4 celdas de título, el atajo no se dibuja. El campo de renombrar ([H8.5](../H8.5-rename-reorder-tabs/spec.md)) ocupa el sitio del título.
- **R10** Una pestaña en una pila no dibuja ninguna marca propia: su texto se desvanece a medida que la tapan, y no se dibuja si se ve menos de 2 celdas.
- **R10b** **Abrir, cerrar y mover**: cuando cambian las pestañas (se abre, se cierra o se reordena una), pasan en 180 ms con salida suave de donde estaban dibujadas a su sitio: la nueva crece desde su centro y aparece, la cerrada encoge hacia el suyo y se desvanece, y las demás se deslizan y cambian de ancho. Las pestañas se reconocen por su sesión (`set_tab_ids`).
- **R11** La línea de actividad ([H8.6](../H8.6-tab-activity/spec.md)) va en el borde inferior de la barra, a lo largo de la parte que se ve de su pestaña.

**Atajos (`bamboo-input`)**
- **R12** `Keybinds::trigger_for(&Action)`: el atajo de un solo paso que lleva a la acción, si hay; `Trigger::symbols()` lo escribe con los símbolos de macOS (`⌃⌥⇧⌘` y la tecla en mayúscula: `⌘1`). El atajo de la pestaña `i` es el de `goto_tab:i+1`.

**Aplicación (`bamboo-app`)**
- **R13** **Desplazamiento suave**: activar una pestaña (clic, atajos, abrir, cerrar) desplaza la barra lo justo para que esté en su sitio, en 150 ms con salida suave. La rueda desplaza un ancho de pestaña por paso con la misma animación; el trackpad desplaza los píxeles del gesto sin animación (el gesto dominante, como en H8.7). Un clic en una pila desplaza una pestaña hacia su lado. Desplazar no cambia la activa.
- **R14** **Pasar el ratón**: la pestaña bajo el puntero muestra su `×`, y el puntero sobre la `×` le pone el aro; al salir de la barra o de la ventana deja de mostrarla. Un clic en la `×` cierra esa pestaña, con la misma confirmación que `close_tab` ([H8.2](../H8.2-close-tabs/spec.md)).
- **R14b** **Título de la ventana**: la ventana lleva el título de la pestaña activa y lo sigue al cambiar de pestaña o de título. Si hay errores de configuración o fuentes que faltan, la ventana sigue mostrándolos en su lugar.
- **R15** El `+` abre una pestaña como hoy; arrastrar y renombrar siguen como en H8.5.

**Documentación**
- **R16** Se actualizan `interfaz.md`, `memoria.md` (si cambia algún buffer) y la tabla de specs; la spec de H8.7 enlaza a esta donde queda sustituida.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Título de la ventana | R14b | Manual: cambiar de pestaña, lanzar un programa que ponga título, renombrar | Cumplido |
| Colores y opacidad de la barra en el `.conf` | R8b | Tests de las claves (leer, mostrar, restablecer, valores no válidos), de `Settings` (cambio de colores) y de `BarColors` con estilo (ventana translúcida y opaca). Manual: cambiar las tres claves con la app abierta | Cumplido |
| Pestañas redondeadas; activa con borde, inactivas sin nada | R7, R8 | Tests de la barra (fondo de la activa con esquinas, borde, inactivas del color de la barra). Tests de la opacidad de la barra con `background-opacity`. Manual: tema claro y oscuro, con `background-opacity` | Cumplido |
| Animación al abrir y cerrar | R10b | Tests de `transition` (crece desde el centro, encoge y se desvanece, las demás se deslizan, termina en la disposición). Manual: `cmd+t` y `cmd+w` | Cumplido |
| Título centrado, atajo a la derecha, `×` al pasar el ratón | R9, R12, R14 | Tests de `trigger_for` y `symbols`. Tests de la disposición del texto (centrado, atajo, sin atajo en una estrecha, `×` solo con hover). Manual: pasar el ratón y cerrar con la `×`, con y sin programa en marcha | Cumplido |
| Desplazamiento con pilas y la activa fija | R1 a R6, R10, R11, R13 | Tests de `TabStrip` (una pestaña ocupa todo el ancho; sin desborde; pilas contra el borde sin asomar; orden delante/detrás; activa fija en los dos bordes y las demás parándose a su lado; `visible`; `hit` de pestaña, `×`, pilas y `+`; `scroll_showing`). Manual: 30 pestañas; rueda, trackpad, `cmd+1`/`cmd+9`, `cmd+t`, reducir la ventana | Cumplido |
| `+` a la derecha del todo | R1, R15 | Tests de `TabStrip` (el `+` pegado al margen con 1 y con 30 pestañas) | Cumplido |
| Documentación | R16 | `interfaz.md`, `memoria.md`, tabla de specs | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **Píxeles en lugar de celdas**: las esquinas redondeadas, el título centrado y el desplazamiento suave no caben en una rejilla. La disposición sigue siendo una función pura de `bamboo-ui` que comparten el renderer y el clic, ahora en `f32`.
2. **Pilas al estilo de las pestañas apiladas**: cada pestaña tiene una posición natural (`i × ancho − scroll`) limitada por su sitio en la pila de cada borde. Así el apilado sale solo del desplazamiento, sin estado propio, y es continuo mientras se anima.
3. **Sin flechas**: las pilas ya dicen que hay más pestañas a ese lado y un clic en ellas desplaza.
4. **La `×` sustituye al relleno izquierdo solo al pasar el ratón**: el título queda centrado siempre porque se reserva el mismo sitio a los dos lados.
5. **El atajo sale de los atajos configurados**: si el usuario cambia o quita `goto_tab:3`, la pestaña 3 lo refleja.
6. **La rama sale de `main`** (`feat/tab-bar-style`).
