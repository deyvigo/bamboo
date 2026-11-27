# Diseño H5.1

Enlaces: [tipografia.md](../../tipografia.md), [spec](spec.md), [H1.2](../H1.2-text-grid/diseno.md), [H4.2](../H4.2-config-reload/diseno.md).

## Dónde va cada cosa
```
.conf ──► bamboo-config: Config { font_family, font_features: Vec<Feature> }
                │
                ▼
        bamboo-app: Settings { font_family, font_features } ──► Changes
                │
                ▼
Renderer::set_font(family, features) ──► GridRenderer::rebuild_font (atlas nuevo, daño total)
                │
                ▼
bamboo-font:  Font::open(family)  ·  Font::shape(&[char], FaceStyle, &[Feature]) -> Vec<Cluster>
                                 Font::rasterize_glyph(glyph, style, piece, cells) -> celda
```

## `bamboo-config`
- `font-features` sale de `PENDING`. `Feature { tag: [u8; 4], on: bool }`; `apply` parsea la lista (`a, -b, +c`). Las etiquetas inválidas se avisan como las demás claves de lista. `Reload::Live`.

## `bamboo-font`
- Nuevo módulo de búsqueda: recorre los tres directorios de fuentes, lee el nombre de familia (`name` ID 1/16) de cada archivo y agrupa las cuatro caras. Sin caché en disco; la búsqueda ocurre al arrancar y en las recargas que cambian la familia.
- `Font::shape`: crea el `harfrust::Shaper` desde los mismos bytes del `mmap` (sin copia) y devuelve, por run, una lista de `Cluster { start_cell, cells, glyph }`. Un glifo que no es ligadura da `cells == 1`.
- `Font::rasterize_glyph(glyph_id, style, piece, cells, out)`: rasteriza el glifo (ancho de `cells` celdas, origen en la primera) y devuelve la celda `piece`. Los glifos de una celda siguen por `rasterize` por carácter, que no cambia.

## `bamboo-render`
- La clave del atlas pasa de `(char, FaceStyle)` a un enum `GlyphKey { Char(char, FaceStyle), Piece { glyph: u32, style: FaceStyle, piece: u8, cells: u8 } }`.
- `write_row` divide la fila en runs por `FaceStyle`, los shapea y, por cada cluster de N ≥ 2 celdas, pide al atlas las N ranuras. Los clusters de una celda usan el camino de hoy.
- Solo se shapean las filas que `collect_dirty_rows` ya marca: el coste es proporcional al daño.

## `bamboo-app`
- `Settings` y `Changes` ganan `font_family` y `font_features`; `apply_settings` llama a `set_font`, que reconstruye el atlas.

## Alternativas descartadas
- **Shaping con `swash`:** menos cobertura de `GSUB`/`calt`, y en H1.2 se decidió no usarlo para esto.
- **Atlas de glifos de ancho variable y shader con instancias de varias celdas:** más flexible, pero cambia el shader, el formato de instancia y el daño por celda. Se descarta mientras el recorte en trozos baste.
- **Shapear por celda con contexto:** no produce ligaduras.
