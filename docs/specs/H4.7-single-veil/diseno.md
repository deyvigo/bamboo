# Diseño H4.7

Enlaces: [spec](spec.md), [H4.5](../H4.5-background-opacity/diseno.md).

## Dónde estaba el segundo velo
```
NSWindow.backgroundColor = background con alfa a   ← barra de título y fondo de TODA la ventana
 └ CAMetalLayer (superficie PostMultiplied)
     fondo por defecto de las celdas y limpieza = background con alfa a   ← segundo velo
```
Contenido: `1 - (1 - a)²`. Barra: `a`.

## Cambio
- `GridRenderer::default_background_alpha() -> u8`: 255 con opacidad 1; con la pantalla invertida, `alpha_byte(opacity)`; en cualquier otro caso, 0.
- `cell_instance` usa ese alfa para las celdas con fondo por defecto, y `clear_color` el mismo alfa (con alfa 0, el color es `(0, 0, 0, 0)`, ya premultiplicado).
- `grid.wgsl` no cambia: con alfa 0 en el fondo, `mix(bg · 0, fg, cobertura)` y `mix(0, 1, cobertura)` dan el texto premultiplicado por su cobertura, que compone bien sobre el color de la ventana.
- `set_opacity` y el cambio de `?5` ya fuerzan la reconstrucción de las filas; lo único nuevo es que cambiar entre dos opacidades menores que 1 no cambia los píxeles (el alfa es 0 en las dos), así que `set_opacity` puede saltarse la reconstrucción si no cruza el 1 y `?5` no está activo.

## Alternativas descartadas
- **Dibujar bajo la barra** (`fullsize_content_view`): ver la decisión 1 de la spec.
- **Poner el color de la ventana transparente y pintar la barra aparte:** la barra la pinta el sistema, no Bamboo.
