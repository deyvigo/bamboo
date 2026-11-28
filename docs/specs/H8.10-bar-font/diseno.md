# Diseño H8.10

Enlaces: [spec](spec.md), [H8.8](../H8.8-tab-bar-style/spec.md) (estilo de la barra), [H5.3](../H5.3-fallback-wide/spec.md) (respaldo de fuentes), [H8.5](../H8.5-rename-reorder-tabs/spec.md) (renombrar).

## Dónde se engancha
```
bamboo-config   keys.rs: bar-font-family (system | familia)                            R1
bamboo-font     Font::load_system_ui; Font::shape_line -> glifos con su x y el ancho    R2, R3, R5
                rasterize_glyph: un glifo en un mapa de su ancho de tinta (≤ 2 em)     R6
bamboo-app      load_bar_font usa bar-font-family; recarga en caliente                 R1, R4
bamboo-render   TextRun proporcional: glifos con x propia en lugar de celdas           R5, R6
                ancho de texto medido para centrar, cortar con `…` y el campo          R5, R7
```

## Por qué se corta hoy
La barra dibuja cada carácter en una celda de la fuente del terminal, y su glifo se rasteriza en un hueco del atlas del tamaño de esa celda. Medido con Menlo, la monoespaciada por defecto, a 14 pt (celda de 17 px): `✳`, `✻`, `✽`, `✢`, `●`, `○` y `◯` tienen tinta en las columnas de los dos bordes, es decir, se salen de la celda y el atlas los corta.

## Texto proporcional
- `Font::shape_line(chars, style, out) -> width`: harfrust con los avances en píxeles (`LineGlyph { glyph, x }`), con la misma cadena de respaldo por carácter que `shape`; las fuentes que da el sistema, con el avance de CoreText. Una cara de una fuente variable se da forma a su `wght`, para que la negrita tenga sus avances.
- Los huecos del atlas de las barras miden 2 em de ancho y el alto de la celda; el origen del glifo queda a 0,5 em del borde izquierdo (`rasterize_line_glyph`, `rasterize_line_color`). La instancia es ese hueco, escalado al tamaño del texto, en `x − 0,5 em`.
- La escena sigue sin GPU: recibe un `Measure` que mide un texto al tamaño del texto o del atajo. En la aplicación lo mide la fuente de las barras; en los tests, una fuente de celdas o una proporcional de prueba.
- `TextRun` ya no lleva celdas anchas: su texto se coloca por avances desde `x`. Centrar y cortar con `…` (búsqueda binaria del principio más largo que cabe con `…`) usan los anchos medidos.
- El campo de renombrar mide el principio de cada carácter. Dibuja el texto entero, encima el cursor y encima la letra del cursor invertida.
- La celda de una fuente mide el avance de `0` (o de `M` si no lo tiene): igual en una monoespaciada, y en una proporcional el ancho medio de una letra, que es lo que usan los tamaños de la barra (la `×`, `tab-min-width`).

## Alternativas descartadas
- **Ensanchar solo la celda del atlas para los símbolos**: arregla el corte, pero con una fuente de interfaz el texto en celdas se ve espaciado.
- **Una clave por barra** (`tab-font-family`, `sidebar-font-family`): las dos barras se ven juntas; una basta.
