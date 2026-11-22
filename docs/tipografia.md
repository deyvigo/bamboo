# Tipografía y ligaduras

## Selección de fuente

```conf
font-family = JetBrains Mono
font-family = Symbols Nerd Font    # fallback
font-size = 14
```

La primera `font-family` es la principal; las siguientes se consultan en orden cuando falta un glifo. Si ninguna tiene el carácter, se usa una fuente del sistema (emoji, CJK). Si una familia no existe se muestra un aviso con su nombre. `utrr +list-fonts` lista las disponibles.

## Ligaduras

Las ligaduras se controlan con `font-features`:

```conf
font-features = calt, liga       # activadas (defecto)
font-features = -liga, -calt     # desactivadas
```

Funcionamiento:

1. Las celdas consecutivas con el mismo estilo (fuente, peso, cursiva) forman un *run* que se shapea de una vez con las características configuradas.
2. Los *clusters* resultantes se mapean a celdas: una ligadura de N caracteres ocupa N celdas y se dibuja una sola vez, alineada a la primera. El grid sigue siendo de celdas fijas.
3. Bajo el cursor la ligadura se **rompe** (`font-ligatures-cursor = break`) para poder editar con claridad. Con `keep` se mantiene.
4. Las selecciones parciales también rompen la ligadura afectada.

Ejemplo de prueba: `echo '-> => != === >= <= |>'`.

## Caracteres anchos y símbolos

- Los caracteres de doble ancho (CJK, emoji) ocupan 2 celdas, calculado con `unicode-width`.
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
