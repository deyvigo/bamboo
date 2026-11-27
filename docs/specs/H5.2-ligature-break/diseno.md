# Diseño H5.2

Enlaces: [tipografia.md](../../tipografia.md), [spec](spec.md), [H5.1](../H5.1-ligatures/diseno.md).

## Dónde va cada cosa
```
.conf ──► bamboo-config: Config { font_ligatures_cursor: LigaturesCursor }   (enum propio, como BlinkStyle)
                │
                ▼
        bamboo-app: Settings { break_ligatures_at_cursor: bool } ──► Changes
                │
                ▼
Renderer::set_break_at_cursor(bool)        Renderer::set_ligature_breaks(Vec<(fila, col)>)   (H6.2 lo usa)
                │                                          │
                └──────────────────┬───────────────────────┘
                                   ▼
        GridRenderer: celdas que rompen = cursor visible (si está activo) + celdas externas
                                   ▼
        shape_row(fila): Font::shape(chars, cara, &celdas_que_rompen, out)
```

## `bamboo-config`
- Enum `LigaturesCursor { Keep, Break }` (`Default` = `Keep`) y la clave `font-ligatures-cursor`, igual que `cursor-blink-style`: `values: "break or keep"`, `Reload::Live`. Sale de `PENDING`.

## `bamboo-font`
- `Font::shape` gana un parámetro `breaks: &[usize]` (celdas del run donde se rompe).
- Tras el shaping normal, para cada celda de `breaks` se busca el glifo sustituido al que pertenece: el grupo son las celdas con una `Part` de ese glifo (más su celda de origen). Si la celda es de un glifo sin sustituir, no hay grupo.
- Con grupos, el run se divide en tramos: lo anterior al primer grupo, cada grupo y lo posterior. Los grupos se shapean con las características apagadas (o sea, un glifo llano por carácter) y los demás tramos con las configuradas. Los resultados se copian a `out` en su sitio.
- Sin `breaks`, o sin grupo, el camino es el de H5.1: un solo shaping, sin coste añadido.

## `bamboo-render`
- `GridRenderer` guarda `break_at_cursor: bool`, `external_breaks: Vec<(usize, usize)>` y `applied_breaks: Vec<(usize, usize)>` (las celdas que usó el último frame).
- En `prepare`, antes de recoger las filas con daño, calcula las celdas que rompen ahora (cursor visible y `break_at_cursor`, más las externas) y las compara con `applied_breaks`. Las filas de las celdas que difieren se añaden a las filas a reconstruir.
- `shape_row` pasa a `Font::shape` las celdas de esa fila, convertidas a índices dentro de cada run.
- `write_cursor` ya llama a `shape_row` para la fila del cursor, y usa las mismas celdas.
- `Renderer::set_break_at_cursor` y `Renderer::set_ligature_breaks` marcan la fila afectada, no el atlas.

## `bamboo-app`
- `Settings` y `Changes` ganan `break_ligatures_at_cursor`; `apply_settings` llama a `set_break_at_cursor`.

## Alternativas descartadas
- **Rangos de características de `harfrust` solo en el grupo:** dependen de cómo cada fuente escribe sus reglas `calt` y pueden dejar a medias un glifo que se apoya en los anteriores.
- **Guardar qué filas tienen ligaduras para reconstruir solo esas al mover el cursor:** más estado para ahorrar una fila.
- **Romper solo en la fase encendida del parpadeo:** la ligadura parpadearía.
