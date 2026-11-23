# Tipografía y ligaduras

## Selección de fuente

```conf
font-family = JetBrains Mono
font-family = Symbols Nerd Font    # fallback
font-size = 14
```

La primera `font-family` es la principal; las siguientes se consultan en orden cuando falta un glifo. Si ninguna tiene el carácter, se usa una fuente del sistema (emoji, CJK). Si una familia no existe se muestra un aviso con su nombre.

> **Estado (H5.1):** solo se usa la primera `font-family`, buscada por nombre en `/System/Library/Fonts`, `/Library/Fonts` y `~/Library/Fonts` (y sus subcarpetas); si no existe se usa Menlo y se avisa en el log. El fallback entre familias llega en H5.3. Las fuentes variables se dibujan con su peso por defecto: la negrita real de una variable llega en H5.5. `utrr +list-fonts` lista las disponibles.

## Ligaduras

Las ligaduras se controlan con `font-features`:

```conf
font-features = calt, liga       # activadas (defecto)
font-features = -liga, -calt     # desactivadas
```

Funcionamiento:

1. Las celdas consecutivas de una fila con la misma cara (peso, cursiva) forman un *run* que se shapea de una vez con las características configuradas. El color no parte el run.
2. Cada glifo resultante se coloca en su celda. Un glifo que el shaper sustituyó (una ligadura, o una alternativa contextual como las flechas de Fira Code, que dibujan el glifo del último carácter hacia atrás) se rasteriza una vez y se reparte en todas las celdas que toca su tinta: cada celda guarda en el atlas su trozo, así que el grid sigue siendo de celdas fijas y el shader no cambia. Cada celda conserva sus propios colores.
3. Con `font-ligatures-cursor = break`, la ligadura bajo el cursor se **rompe** para poder editar con claridad: todas las celdas del glifo sustituido se dibujan como caracteres sueltos (se vuelven a shapear aparte, sin las características que unen caracteres) y el resto de la fila no cambia. Con `keep` (defecto) se mantiene entera. Rompe mientras el cursor es visible, sin mirar el parpadeo ni el foco, para que la ligadura no aparezca y desaparezca.
4. Las selecciones parciales también romperán la ligadura afectada. El renderer ya admite un conjunto de celdas donde se rompe (el cursor es la primera); la selección con el ratón y su conexión llegan con H6.2.

Ejemplo de prueba: `echo '-> => != === >= <= |>'`.

## Caracteres anchos y símbolos

- Los caracteres de doble ancho (CJK, emoji) ocupan 2 celdas, calculado con `unicode-width`. En la rejilla son una celda izquierda con el carácter y una derecha vacía con su mismo estilo; el glifo se dibuja repartido en las dos y el cursor sobre cualquiera de las dos mitades cubre el par. Si queda en la última columna, pasa a la línea siguiente (con auto-wrap) o se descarta. Escribir, borrar o insertar sobre una mitad deja la otra en blanco. Los caracteres de ancho ambiguo ocupan una celda, y los de ancho cero y los combinantes siguen ocupando una (hasta una historia propia).
- **Estado (H5.3 fase A):** el ancho doble ya funciona, pero hasta la fase B (fallback) la fuente por defecto no tiene glifos CJK ni emoji y se ven como el cuadro `.notdef`; los emoji en color llegan con la fase C.
- Los iconos Nerd Font se resuelven por fallback.
- **Box drawing y Powerline** (U+2500–U+259F y símbolos de separador) se dibujan de forma procedural para que encajen sin huecos entre celdas, independientemente de la fuente.

## Ajustes

| Clave | Efecto |
|---|---|
| `font-size` | Tamaño en puntos; cambia en caliente con `increase_font_size` / `decrease_font_size` / `reset_font_size` |
| `font-weight`, `font-weight-bold` | Pesos normal y negrita |
| `line-height` | Multiplicador de altura de línea |
| `letter-spacing` | Espaciado extra por celda |

## Atlas de glifos

- Textura GPU de máscara monocroma; atlas de color separado para emoji, creado solo cuando aparece el primero.
- Comienza en 512×512 y crece por páginas; política LRU para expulsar glifos poco usados.
- Clave de caché: (fuente, glifo, tamaño, subpíxel). Se invalida al cambiar fuente, tamaño o factor de escala.
- No se conserva una copia del atlas en RAM de CPU tras subirlo a la GPU.

## Caché de shaping

Por línea, con hash de su contenido y estilo. Acotada (LRU) a las líneas visibles más un margen, para no reshapear líneas sin cambios ni crecer sin límite.
