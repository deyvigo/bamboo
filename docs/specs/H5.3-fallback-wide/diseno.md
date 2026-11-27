# Diseño H5.3

Enlaces: [tipografia.md](../../tipografia.md), [spec](spec.md), [H5.1](../H5.1-ligatures/diseno.md), [H5.2](../H5.2-ligature-break/diseno.md).

## Fase A — Ancho doble
```
unicode-width ──► bamboo-term: print(c) escribe WIDE + SPACER (flags de Cell)
                      │
                      ▼
bamboo-render: shape_row pasa a Font::shape las celdas WIDE   (la tinta se reparte en el par)
cursor: CursorKey { wide: bool }   (instancia del cursor para el par)
```
- `bamboo-term` gana la dependencia `unicode-width`. `Cell::WIDE = 2`, `Cell::SPACER = 4` (el 1 es `PROTECTED`).
- Una función `write_cell(row, col, cell)` que pone una celda y limpia la mitad opuesta si la que se pisa era un par; `print`, `ECH`, `EL`, `ED`, `ICH` y `DCH` pasan por ella o por `fix_wide_edges(row, from, to)`, que mira los bordes del rango tocado: si el borde izquierdo es un `SPACER` o el derecho es un `WIDE`, blanquea esa mitad.
- `resize` de columnas llama a la misma función en el borde nuevo.
- `Font::shape` gana `wide: &[usize]` (celdas izquierdas de pares): el glifo de esa celda se trata como uno sustituido, y su tinta se reparte por las dos celdas, recortada al par. La celda `SPACER` se pasa al shaper como espacio.
- Cursor: `CursorKey` gana `wide`; el buffer del cursor lleva dos instancias (izquierda y derecha) cuando es ancho. El contorno hueco usa dos bits nuevos del byte de cursor: «sin borde derecho» y «sin borde izquierdo». La barra solo se dibuja en la izquierda. Con `wide` no hay `animated`.

## Fase B — Fallback y aviso
```
bamboo-app: load_font(settings) ──► Font::load_families(&[familias]) -> (Font, Vec<String> ausentes)
bamboo-font: Font { faces principales, fallbacks: Vec<Fallback>, system: Option<…> }
           Font::shape: por tramos de fuente ──► Part { glyph, dx, font }
```
- `Font` guarda las familias de respaldo ya buscadas pero sin abrir (`FallbackFont::Pending(family)`), y las abre (`mmap`) al primer carácter que la anterior no tiene. El índice de fuente de `Part` es la posición en `[principal, respaldos…, sistema]`.
- El respaldo del sistema: `system::SystemFont::for_char(base, ch, size_px)` con CoreText (`CTFontCreateForString` sobre la fuente principal). La fuente que devuelve se **dibuja con CoreText** (`CTFontDrawGlyphs` en un contexto de bitmap de solo alfa), porque las fuentes CJK del sistema de macOS 26 guardan los contornos en un formato propio de Apple que `swash` no lee (ver la decisión 2 de la spec). `Slot::System` guarda el `CTFont` ya al tamaño de la rejilla; el glifo es el `CGGlyph` de `CTFontGetGlyphsForCharacters` y la tinta se mide con `CTFontGetBoundingRectsForGlyphs`. Un carácter que nadie tiene (`LastResort`) se recuerda para no volver a preguntar.
- `shape` mira los caracteres del run: si la fuente actual no tiene el glifo (cmap da 0), el carácter se manda a la siguiente. El run se parte en tramos de la misma fuente; cada tramo se shapea con su fuente y las características. Una ligadura no cruza tramos.
- `Font::rasterize_cell` abre el glifo en la fuente de su `Part`. El tamaño en píxeles y la línea base son los de la principal.
- Avisos: `load_font` devuelve las familias ausentes; `Gui` crea `Warning`s (sin línea, `font family not found: X`) y los une a los de la configuración para `window_title`. Se recalculan solo si `Changes.font_family`.
- `+list-fonts`: `bamboo_font::list_families() -> Vec<String>`, la misma búsqueda recursiva de H5.1 leyendo los nombres de familia de cada archivo; la CLI de `bamboo-app` la imprime.

## Fase C — Emoji en color
```
Font::rasterize_cell ──► Raster::Mask(Vec<u8>) | Raster::Color(Vec<u8> RGBA)
GlyphAtlas (máscara)        ColorAtlas (RGBA8, creado con el primer color, 1×1 antes)
instancia.glyph: bit 31 = «está en el atlas de color»
grid.wgsl: segundo binding (textura de color); si el bit está puesto, muestrea RGBA y mezcla sobre el fondo
```
- Como la fase B dibuja con CoreText las fuentes que da el sistema, el emoji sale de ahí: `SystemFont::draw_color` pinta el glifo con `CTFontDrawGlyphs` en un contexto de bitmap RGBA premultiplicado, escalado con la matriz del contexto para caber en `span` celdas (sin deformarlo ni pasar de 1) y centrado en ellas. `Font::is_color(cell)` y `Font::rasterize_color_cell` son la API; `swash` no interviene. `Part` gana `span` (cuántas celdas ocupa la imagen: 2 en un carácter ancho, 1 si no, 0 si no es de color).
- La marca de «es de color» es el rasgo `kCTFontTraitColorGlyphs` de la fuente, no del glifo.
- `ColorAtlas` reutiliza `AtlasLayout` y `SlotMap` con celdas de 4 bytes. Se crea con la primera subida; antes, el binding apunta a una textura 1×1.
- El bind group se recrea al crear el atlas de color (una vez) y al reconstruir los atlas.

## Alternativas descartadas
- **Lista fija de fuentes del sistema para el respaldo:** frágil entre versiones de macOS (ver decisión 2).
- **Cambiar `Cell` para guardar combinantes ahora:** fuera de la historia (decisión 3).
- **Un atlas RGBA único para todo:** cuatro veces más memoria para texto que casi nunca lleva color.
- **Escalar el emoji en la GPU con un cuadrado más grande:** el shader asume un cuadrado por celda; escalar en CPU una vez por glifo no lo cambia.
