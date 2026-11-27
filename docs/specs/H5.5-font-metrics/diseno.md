# Diseño H5.5

Enlaces: [tipografia.md](../../tipografia.md), [configuracion.md](../../configuracion.md), [spec](spec.md), [H5.4](../H5.4-procedural-lines/diseno.md).

## Dónde se engancha
```
bamboo-config   keys.rs: font-weight, font-weight-bold, line-height, letter-spacing  (fuera de PENDING)
                 └─ Config { font_weight: Weight, font_weight_bold: Weight, line_height: f32, letter_spacing: f32 }
bamboo-app      Settings + Changes { font_metrics, font_weight }
                 ├─ font_metrics → Font::set_metrics(...) → atlas nuevo → terminal.set_cell_pixels → update_grid → PTY
                 └─ font_weight  → Font::set_weights(...)  → atlas.reset() + force_all (como font-features)
bamboo-font     Font { metrics: CellMetrics, natural: CellMetrics, spacing, weights }
```

## `bamboo-font`
- **Métrica natural y ajustada.** `cell_metrics(font, size_px)` sigue calculando la celda natural. Una función nueva `adjust(natural, line_height, letter_spacing_px) -> (CellMetrics, offset_x)` aplica R4 y R5; `Font` guarda las dos y `cell_metrics()` devuelve la ajustada. `blit` usa `offset_x` al colocar el glifo (`left += offset_x`) y la línea base ya desplazada.
- **Pesos.** `FaceStyle` y `slot()` no cambian (siguen siendo cuatro cuencas). Lo que cambia es cómo se llena cada una:
  - `find_faces` pasa a recoger **todas** las caras de un archivo o familia con su peso y su cursiva, y `choose(faces, italic, weight)` elige la de peso más cercano (empate: la más pesada). Se calcula al cargar y al cambiar los pesos, no en cada glifo.
  - Una cara con eje `wght` (`swash::FontRef::variations()`) guarda su rango. Al dibujar, `Font::blit` pasa a `ScaleContext::builder(font).variations([("wght", w)])`, y no se shapea con la variación: `harfrust` usa la instancia por defecto, porque en una monoespaciada los glifos que elige son los mismos en todos los pesos y la tinta cae en la celda, no en los avances. El valor se recorta al rango del eje.
- **Respaldos.** Una familia de respaldo `Pending` guarda ahora todas sus caras y se resuelve con los mismos pesos al abrirse. La fuente del sistema no cambia.
- **Cambio de peso sin cambiar la celda.** `set_weights` rehace la elección de las cuatro cuencas y las variaciones; no toca `metrics`.

## `bamboo-render`
- `Renderer::set_font_weights` es como `set_font_features`: llama a `Font::set_weights`, `atlas.reset()`, `color_atlas.reset()` y `force_all`.
- `Renderer::set_font_metrics` hace lo mismo que `set_font_size`: `Font::set_metrics` y `rebuild_font` (atlas nuevo con la celda nueva).
- El shader no cambia: la celda es la del atlas.

## `bamboo-app`
- `Settings` gana `font_weight`, `font_weight_bold`, `line_height` y `letter_spacing_pt`. `Changes` gana `font_metrics` (`line_height` o `letter_spacing`) y `font_weight`.
- `apply_settings`: con `font_family` se carga todo de nuevo (ya incluye los pesos y las métricas); si no, `font_metrics` entra en el mismo camino que `font_size` (`set_cell_pixels`, `update_min_window_size`, `update_grid`) y `font_weight` en el de `font_features`.
- `load_font` aplica pesos y métricas después de cargar, igual que las características.

## Alternativas descartadas
- **Cambiar el tamaño de la fuente para ajustar la altura**: deforma el glifo; el interlineado es solo espacio.
- **Negrita sintética**: engordar el contorno depende del tamaño y de la fuente y no estaba en la historia.
- **Un caché de caras por peso**: la elección es un cálculo barato y se rehace solo al cambiar la configuración.
- **Dibujar con el peso por defecto y variar solo la negrita**: hace que `font-weight` no sirva en fuentes variables.
