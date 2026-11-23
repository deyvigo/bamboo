# Tipografía y ligaduras

## Selección de fuente

```conf
font-family = JetBrains Mono
font-family = Symbols Nerd Font    # fallback
font-size = 14
```

La primera `font-family` es la principal; las siguientes se consultan en orden cuando falta un glifo. Si ninguna tiene el carácter, se usa una fuente que da el sistema (CJK, símbolos, emoji), y si nadie lo tiene se dibuja el `.notdef` de la principal. Si una familia no existe se salta y se avisa por su nombre en el log; el título de la ventana solo avisa si la que falta iba antes de la fuente que se usó (`uTrr: font family not found: X`), así que una de respaldo ausente no lo toca.

Las familias se buscan por nombre en `/System/Library/Fonts`, `/Library/Fonts` y `~/Library/Fonts` (y sus subcarpetas); si ninguna existe se usa Menlo. Una familia de respaldo no se abre hasta que un carácter la necesita, así que una sesión de texto normal no gasta memoria en ellas. `utrr +list-fonts` lista las disponibles.

> **Límites del respaldo:** la fuente que da el sistema se dibuja con CoreText, con una sola cara (sin su negrita ni su cursiva), sin ligaduras ni `font-features`, y al tamaño de la celda de la principal. Las fuentes variables se dibujan con su peso por defecto: la negrita real de una variable llega en H5.5.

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
- **Emoji en color:** un emoji (por ejemplo 😀) sale en color, ocupando dos celdas, con la imagen de la fuente de emoji del sistema (Apple Color Emoji) escalada para caber en el par sin deformarse. El color del texto no lo cambia; el fondo de las celdas y el subrayado se dibujan igual. Las imágenes van a un atlas de color aparte que solo se crea al aparecer el primer emoji (1 MB con las celdas habituales); una sesión sin emoji no lo gasta.
- **Límites de los emoji:** solo salen en color los que da el sistema. Las secuencias (banderas, parejas y familias con ZWJ, tonos de piel y selectores de variación `U+FE0E`/`U+FE0F`) se escriben como caracteres sueltos, cada uno en su celda, hasta la historia de los combinantes. Si pones una fuente de emoji en `font-family`, sus glifos no se dibujan en color.
- Los iconos Nerd Font se resuelven por fallback: con una `font-family` de respaldo que los tenga, o con una Nerd Font instalada si el sistema la encuentra. Un icono de la zona privada más ancho que una celda sigue sobre la celda de al lado si está vacía (si hay algo escrito, se recorta a su celda).
- **Líneas, bloques y separadores:** los caracteres de caja (`U+2500`–`U+257F`), los bloques (`U+2580`–`U+259F`) y los separadores de Powerline `U+E0B0`–`U+E0B7` (triángulos, flechas y semicírculos) se dibujan con código y no con el glifo de la fuente, aunque la fuente lo tenga. Así encajan sin huecos entre celdas, en filas y en columnas, con cualquier fuente, tamaño o `line-height`, y no piden fuentes de respaldo.
  - **Grosor:** una línea clara mide un octavo del ancho de la celda, redondeado y de al menos 1 píxel; la gruesa mide el doble, y una doble son dos líneas claras con un hueco de una entre ellas. Las líneas rectas y los bloques caen en píxeles enteros; las diagonales, los arcos y Powerline se suavizan.
  - **Sombras:** `░ ▒ ▓` son una cobertura uniforme del 25, 50 y 75 % del color del texto, no una trama de puntos.
  - **Estilo:** el color es el del texto; la negrita y la cursiva no los cambian.
  - **Límites:** el resto de separadores de Powerline Extra (`U+E0B8` en adelante), el braille y los sextantes los sigue dibujando la fuente. No hay clave para elegir el grosor ni para volver al glifo de la fuente. `scripts/boxes.sh` los imprime para comprobarlos en la ventana.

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
