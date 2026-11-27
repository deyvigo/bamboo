# Diseño H5.4

Enlaces: [tipografia.md](../../tipografia.md), [spec](spec.md), [H5.3](../H5.3-fallback-wide/diseno.md).

## Dónde se engancha
```
Font::shape(chars)
  ├─ sustituye por ' ' los caracteres de lines::is_drawn()      (no se consulta la fuente ni se abre un respaldo)
  ├─ shapea el resto como hasta ahora
  └─ pone en cada celda sustituida  Part { glyph: ch as u16, dx: 0, font: DRAWN_FONT (255), span: 0 }

Font::blit(part)  ──► font == DRAWN_FONT  ──►  lines::draw(char, CellMetrics, &mut [u8])   (máscara de la celda)
```
- `lines.rs` es un módulo nuevo de `bamboo-font`, sin dependencias nuevas. `is_drawn(ch)` es `matches!(ch, '\u{2500}'..='\u{259f}' | '\u{e0b0}'..='\u{e0b7}')`; todos caben en `u16`.
- El espacio que se mete en lugar del carácter corta el *run* igual que un espacio (R4). La regla de desbordamiento de H5.3 lo ve como una celda vacía y puede dejar en ella la cola de un icono, pero después la celda se **sustituye entera** por la parte dibujada, y esa cola desaparece.
- `Part.font = 255` es el índice reservado de «dibujado con código»; los índices de fuente reales nunca llegan ahí. El atlas no cambia: la clave es el `CellGlyphs`, que ya incluye la parte, y las celdas con el mismo carácter comparten hueco.
- `Font::rasterize` (un carácter suelto) también llama a `lines::draw` para esos caracteres.
- El estilo (negrita, cursiva) entra en la clave del atlas, así que un `─` en negrita ocupa otro hueco con los mismos píxeles. Es un coste mínimo y no merece una excepción.

## Cómo se dibuja
Todo en una máscara `ancho × alto` de bytes, quedándose con el valor mayor donde dos trazos se solapan.

**Rectas** (`U+2500`–`U+254B`, `2550`–`256C`, `2574`–`257F`): una tabla por carácter con el peso de cada brazo, `izquierda, derecha, arriba, abajo ∈ {0, 1 claro, 2 grueso, 3 doble}`. El cálculo se hace en un eje abstracto (a lo largo del brazo, a lo ancho) y se usa dos veces, para los brazos horizontales y para los verticales (transponiendo):
```
L = grosor claro = max(1, round(ancho / 8)),   H = 2·L,   D = 3·L (dos líneas de L con un hueco de L)
p0 = (largo − grosor_del_cruce) / 2     el cruce ocupa [p0, p0 + tp)
brazo negativo (izquierda / arriba): [0, fin)       brazo positivo: [inicio, largo)
```
- Sin brazos perpendiculares, el brazo llega al centro (`p0`). Con perpendiculares, llega al borde del trazo perpendicular (`p0 + tp` para el negativo y `p0` para el positivo) para cubrir la esquina.
- Brazo doble con un cruce doble: cada una de sus dos líneas llega a la línea del cruce que tiene al lado (la interior con la interior) y la exterior rodea la esquina; con cruce a los dos lados, las dos llegan a la línea más cercana (`p0 + L` o `p0 + tp − L`) y el centro queda vacío (`╬`). Un brazo claro o grueso con un cruce doble en los dos lados llega a la línea más cercana, y con uno solo cubre el hueco.
- Los rectángulos caen en píxeles enteros. El centrado es `(total − grosor) / 2` con la división entera.

**Discontinuas**: la línea completa de la tabla (peso 1 o 2) recortada por huecos: `N` tramos de `largo / N`, con un hueco de `max(1, round(tramo / 4))` repartido mitad a cada lado del tramo.

**Redondeadas, diagonales y Powerline**: cobertura calculada por píxel. Los trazos (arcos, diagonales, flechas y semicírculos huecos) miden la distancia del centro del píxel a una poligonal (el arco se muestrea en 48 segmentos) y la cobertura es `clamp(L/2 + 0.5 − distancia, 0, 1)`. Los rellenos (triángulos y semicírculos) muestrean 8×8 puntos por píxel contra la forma. Las poligonales de las flechas y las diagonales se alargan más allá de la celda y se recortan en el borde para que el corte sea limpio.

**Bloques**: las fracciones se redondean en el borde (`round(alto · n / 8)`); las dos mitades de un cuadrante comparten el mismo borde redondeado, así que suman la celda. Las sombras son un valor uniforme (64, 128 y 191).

## Alternativas descartadas
- **Leer las líneas de la fuente y alargarlas**: depende de cada fuente y no arregla los huecos entre filas con `line-height`.
- **Dibujarlas en el shader**: el shader no tiene la tabla de brazos ni el cálculo de la distancia; haría falta un camino de dibujo nuevo y no se aprovecharía el atlas.
- **Una trama de puntos para las sombras**: depende del tamaño de la celda y se ve como ruido en la escala 1.
