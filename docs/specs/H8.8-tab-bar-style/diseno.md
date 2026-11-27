# Diseño H8.8

Enlaces: [spec](spec.md), [H8.7](../H8.7-many-tabs/diseno.md) (`TabStrip` en celdas, al que sustituye).

## Dónde se engancha
```
bamboo-ui      StripBar { width, cell, scale }; StripOptions { min_width, scroll }   R1 a R6
             TabStrip { tabs: Vec<TabPlace>, width, new_tab, scroll, max_scroll,
                        count, active }; TabPlace { index, x, natural, visible,
                        stack }; hit → Tab | Close | ScrollLeft | ScrollRight | NewTab
             front_to_back(); scroll_showing(index)
bamboo-input   Keybinds::trigger_for(&Action); Trigger::symbols()                   R12
bamboo-render  grid/tab_bar.rs: BarInstance (40 B), bar.wgsl, dos pipelines        R7 a R11
             (fondo sin mezcla, resto con mezcla premultiplicada); set_tab_hover,
             set_tab_shortcuts, set_tab_strip(StripOptions)
bamboo-app     BarScroll (animación); hover; Hit::Close → close_tab_at(index)       R13 a R15
```

## Disposición (`bamboo-ui`)
Todo en píxeles, con `pt = scale`:
- `margin = 6 pt`; `new_tab = [width − margin − (alto − 2 × 2 pt) − 2 pt, width − margin)` (el círculo del alto de las pestañas y su hueco); la zona de las pestañas es `[margin, new_tab.start)`, de ancho `T`.
- `w = max(T / n, min_width × cell)`: sin máximo, las pestañas llenan la barra. Desborda si `n × w > T`; entonces `max_scroll = n × w − T` y `scroll` se limita a `[0, max_scroll]`.
- Para cada pestaña `i`:
  - `natural_i = i × w − scroll`
  - para las que no son la activa, `lo_i = 0` y `hi_i = T − w`: los bordes; pero las que van después de la activa `a` se paran en su extremo derecho cuando está fija a la izquierda, `lo_i = w`, y las de antes en su inicio cuando está fija a la derecha, `hi_i = T − 2w` (si `hi < lo`, `hi = lo`). Con la activa en su sitio estos límites no alcanzan a nadie: `natural_i ≥ (i − a) × w`. Las pilas no se escalonan: una primera versión dejaba asomar 3 pt de cada una (hasta 4), y como las inactivas no tienen fondo ni borde, solo quedaba una franja vacía.
  - `x_i = clamp(natural_i, lo_i, hi_i)` (relativo a la zona; se suma `margin`).
  - La activa va después, delante de todas, con `[0, T − w]`: pegada al borde, sin moverse. Versiones anteriores la ponían a la profundidad de la pila que había (se movía mientras pasaban por debajo) y luego a una pila entera del borde (quedaba un hueco).
  - Está en la pila izquierda si `x_i > natural_i`, en la derecha si `x_i < natural_i`.
- **Delante**: la activa delante de todas. Entre `i < j` que se solapan, `j` está delante si alguna de las dos está en la pila izquierda; si no, `i`.
- **Visible**: el rectángulo de la pestaña menos los de las que tiene delante. Con anchos iguales el resultado es un solo tramo: el borde derecho más a la derecha de las que tiene delante y empiezan antes, y el borde izquierdo más a la izquierda de las que empiezan después. Se miran todas las que distan menos de `w` (la activa puede estar fuera del orden de las demás).
- Sin desborde `natural_i ∈ [lo_i, hi_i]` siempre, así que no hay pilas.
- `scroll_showing(i)`: con los límites de `i` (los de la activa, o los de arriba), `natural_i ∈ [lo_i, hi_i]` ⇔ `scroll ∈ [i × w − hi_i, i × w − lo_i]`; se limita el actual a ese intervalo y a `[0, max_scroll]`.
- `hit(x)`: el `+`; si no, la pestaña delante cuyo `visible` contiene `x` (la activa primero). En ella: `Close` si `x` cae en la celda de la `×` y esa celda se ve entera; `ScrollLeft`/`ScrollRight` si está en una pila, no es la activa y se ve menos de `w / 2`; si no, `Tab`.

## Contenido de una pestaña
- `pad = 12 pt`, el radio de los extremos, para que nada toque la curva del borde. Reserva a cada lado: `side = pad + max(1, celdas del atajo) × cell`. Si el título se queda con menos de 4 celdas, sin atajo: `side = pad + cell`.
- El texto usa una celda del 85 % (`text_cell`, redondeada a píxel); la `×` y su hueco siguen en celdas del terminal, que es donde la encuentra el clic. El shader lee el glifo entre los cuatro texels de alrededor (`(p − rect.xy) × cell / rect.zw`), que con el tamaño de la celda cae justo en uno.
- Atajo, al tamaño de la celda del terminal (`TextRun { big: true }`, en su propia fila centrada), de derecha a izquierda (`Piece`): la tecla; un hueco de 0,4 celdas; el `⌘` como `Shape::Command` (instancia con radio negativo y `border = 1`: en `bar.wgsl`, los lados de un cuadrado de media anchura `e` que siguen hasta `2e` y un lazo de radio `e` en cada esquina, abierto hacia el cuadrado), de 1,1 celdas, con la base en la línea base; otros modificadores como glifos en dos celdas, media celda hacia dentro. El `+` también va a ese tamaño.
- Título: `fit_cells` en `floor((w − 2 × side) / text_cell)` celdas, centrado en la pestaña (redondeado a píxel).
- Atajo: alineado a la derecha en `x + w − pad`. `×`: en `x + pad`, solo con hover; con `TabHover { close: true }`, un rectángulo sin relleno, con borde y radio de medio lado (2 veces la `×`) la rodea.
- Campo de renombrar: alineado a la izquierda del hueco del título; el cursor y la selección son rectángulos sin radio.

## Renderer
- `TabBarStyle { background, border, opacity }` (del `.conf`) entra en `BarColors::new`: con la ventana translúcida, `opacity` es el alfa de la zona y de la activa; con la opaca, `mix(fondo, zona, opacity)` con alfa 1.
- `bar.wgsl` con su propio bloque uniforme (80 B, con la zona y el color de fuera): superficie, celda, rectángulo de la activa y su radio, ancho del borde, slots por fila, colores de la barra y de la activa.
- `BarInstance { rect: [f32; 4], clip: [f32; 2], color, border, radius: f32, glyph }`. `glyph == 0` es un rectángulo redondeado (SDF con antialiasing, relleno y borde), o un aspa de esquina a esquina si `radius < 0` (`−radius` es el trazo), que es la `×`; si no, un glifo del atlas (normal o en color) en `rect.xy`.
- **Fondo**: una instancia que cubre la barra con el pipeline **sin mezcla**, que pinta el terminal alrededor de la píldora de la zona de pestañas (`zone`: el rectángulo que cubren las pestañas, del alto de ellas, con su mismo radio; el `+` queda fuera, en un círculo con borde del mismo alto, pegado al final de su botón, y su cruz es una instancia con radio negativo y `border = 2`) y el color de la barra dentro de ella (como hoy, sustituye al color de limpieza): mezcla el color de la barra con el de la activa según la cobertura de su rectángulo redondeado. La barra y la activa tienen la misma opacidad, `1 − (1 − opacity) / 2`, así que el borde redondeado no deja ver un salto de transparencia.
- **Resto**: borde de la activa, cursor y selección del campo, glifos y línea de actividad, con el pipeline de **mezcla premultiplicada**, en orden de atrás adelante.
- El grupo de enlace de la barra se crea de nuevo siempre que el del grid (el atlas cambió).
- Un solo búfer de instancias que crece si hace falta; se reescribe cuando la barra está sucia (también en cada paso de la animación).

## Transiciones
- `Drawn { id, index, x, width, visible, content_width, label, fade }`: dónde se dibujó cada pestaña. El renderer guarda la última lista.
- `set_tab_ids` con ids distintos guarda esa lista como origen y la hora. Mientras dura (180 ms, `1 − (1 − t)³`), la barra está sucia en cada `prepare` y la aplicación pide fotogramas (`tab_bar_animating`).
- `transition(from, target, p)`: las que siguen interpolan `x`, `width` y `visible`; las nuevas crecen desde su centro con `fade = p`; las que se fueron (`index: None`) encogen hacia su centro con `fade = 1 − p` y se dibujan detrás. El contenido se coloca con `content_width` (el ancho final o el que tenía) centrado en el ancho animado y se recorta a `visible`.
- El clic usa siempre la disposición final.

## Aplicación
- `BarScroll { from, to, start }`: `value(now)` con `1 − (1 − t)³` en 150 ms. `animate_to(target)` parte del valor actual; `jump(value)` (trackpad) para la animación.
- `advance_bar_scroll()` en `about_to_wait`: si se está animando, da el valor al renderer y pide el siguiente fotograma en ~8 ms.
- Tras cada cambio que mueve el límite (`refresh_tab_bar`) se guarda el `scroll` limitado.
- Hover: `CursorMoved` en la barra guarda la pestaña bajo el puntero (`Tab` o `Close`); `CursorLeft` y salir de la barra la quitan.

## Alternativas descartadas
- **Seguir con celdas y glifos de esquina**: no hay antialiasing ni desplazamiento por píxeles.
- **Mezcla premultiplicada también para el fondo**: con la barra translúcida, la activa sumaría el velo de la barra al de la ventana.
- **Una pila de líneas aparte de las pestañas**: duplicaría el estado; con el `clamp` las pestañas de la pila son las mismas pestañas.
