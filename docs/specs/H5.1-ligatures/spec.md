# Spec H5.1 — Ligaduras

Historia: [incremento-05-tipografia.md](../../historias/incremento-05-tipografia.md#h51-ligaduras)

**Estado: Verificada**

## Alcance
El terminal dibuja las ligaduras de la fuente de programación elegida. Las celdas consecutivas de una fila con el mismo estilo se shapean juntas con las características OpenType de `font-features`; una ligadura de N caracteres ocupa N celdas y se dibuja una sola vez. Para poder probarlo con Fira Code y JetBrains Mono, `font-family` elige la fuente principal por nombre (hoy es Menlo fija). `font-features` se aplica en caliente (H4.2).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Romper la ligadura bajo el cursor y en selecciones parciales (`font-ligatures-cursor`) | H5.2. Hasta entonces la ligadura se queda entera bajo el cursor |
| Fallback entre varias `font-family`, fuente del sistema para emoji y CJK, aviso de familia inexistente, `+list-fonts` | H5.3 |
| Caracteres de ancho doble | H5.3 |
| Box drawing y Powerline procedurales | H5.4 |
| `font-weight`, `line-height`, `letter-spacing` | H5.5 |
| Caché de shaping por línea con LRU | Si la medición lo pide; ver decisión 4 |
| Cambios de ancho de avance que un shaper pueda dar (fuentes no monoespaciadas) | Fuera: cada glifo se coloca en su celda |

## Requisitos
- **R1** `font-family` (la primera línea) elige la fuente principal: se busca por nombre de familia en `/System/Library/Fonts`, `/Library/Fonts` y `~/Library/Fonts`, con sus cuatro caras (regular, negrita, cursiva, negrita cursiva) cuando existen. Si no se encuentra, se usa la fuente por defecto de hoy (Menlo) y se avisa con el nombre de la familia. Las líneas siguientes se leen pero no se usan (H5.3).
- **R2** `font-features` acepta una lista separada por comas de etiquetas OpenType de 4 letras, con prefijo `-` para desactivar (`-liga`) y `+` o nada para activar. Defecto: `calt, liga`. Una etiqueta inválida se avisa y la clave queda en su valor anterior (como el resto de las claves de lista); `font-features =` restablece el defecto. La clave sale en `bamboo +show-config` y en la plantilla, y sale de las claves ignoradas sin aviso.
- **R3** Cada fila se divide en *runs*: celdas consecutivas con la misma cara (`FaceStyle`) y sin celdas vacías de por medio que no sean espacio. Cada run se shapea de una vez con las características de R2. Un run de solo espacios no se shapea. Los colores y la decoración no parten el run: no afectan a la forma del glifo.
- **R4** Un glifo que el shaper sustituyó (ligadura, o alternativa contextual) se dibuja repartido en todas las celdas que toca su tinta: se rasteriza una vez y cada celda guarda su trozo en su ranura del atlas. Esto cubre las ligaduras de varios caracteres en un solo glifo y las fuentes que, como Fira Code, dibujan el glifo del último carácter hacia atrás sobre los anteriores. Los colores de cada celda se toman de su propia celda, como hoy.
- **R5** Un glifo sin sustituir se dibuja como hoy, recortado a su celda. Sin ligaduras (fuente sin `GSUB`, o `-liga, -calt`) el resultado es idéntico píxel a píxel al de H4.
- **R6** El atlas no crece por ligaduras repetidas: la clave es (glifo, cara, trozo), así que la misma ligadura en cualquier parte de la pantalla reutiliza sus ranuras.
- **R7** Cambiar `font-features` o `font-family` en caliente reconstruye el atlas y marca daño total, y no reinicia el PTY ni cambia el número de filas y columnas salvo que cambie el tamaño de celda de la nueva fuente.
- **R8** Con Menlo (sin ligaduras) la memoria no cambia más allá del shaper cargado; el run de una fila solo se shapea si la fila cambió.
- **R9** `configuracion.md` y `tipografia.md` describen las dos claves, lo que se aplica de `font-family` en esta historia y que `font-ligatures-cursor` llega en H5.2.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Ligaduras activas con Fira Code y JetBrains Mono | R1, R3, R4 | Test de `bamboo-font` con JetBrains Mono incluida en el repositorio (ver decisión 2): `->`, `=>`, `!=`, `===` dan un mismo glifo repartido en N celdas. Manual con Fira Code y JetBrains Mono: `echo '-> => != === >= <= \|>'` | Pasa (tests con JetBrains Mono en `bamboo-font` y en el renderer; probado por el usuario en su ventana real con FantasqueSansM Nerd Font) |
| `font-features = -liga, -calt` las desactiva en caliente | R2, R7 | Tests de `bamboo-config` (lista, prefijos, etiqueta inválida, `=` vacío, `+show-config`); test de `Settings`/`diff`; test del renderer: tras cambiarlo no hay clusters de varias celdas. Manual en la ventana real | Pasa (tests de config, `Settings`/`diff` y renderer; probado por el usuario en su ventana real) |
| Una ligadura de N caracteres ocupa N celdas y se dibuja una sola vez | R4, R6 | Test del renderer con la GPU: los N trozos de `===` juntos reproducen el glifo rasterizado una vez, y dos apariciones usan las mismas ranuras | Pasa (test del renderer: la misma ligadura en otras posiciones y filas no añade ranuras; cada celda conserva sus colores) |
| Sin ligaduras todo es como antes | R5, R8 | Los tests de H1.2 y H2.1 siguen pasando sin tocarlos; test de equivalencia con Menlo | Pasa (los tests de H1.2 y H2.1 y los snapshots con Menlo, sin tocar; `a_plain_cell_draws_what_rasterize_draws`) |
| Elegir la fuente por nombre | R1 | Tests de búsqueda de familia (encontrada, inexistente con aviso, caras faltantes); manual con `font-family = JetBrains Mono` | Pasa (tests de `load_family`; probado por el usuario con `font-family = FantasqueSansM Nerd Font`) |
| Documentación | R9 | `configuracion.md`, `tipografia.md` y el ejemplo | Pasa (`configuracion.md`, `tipografia.md`; el ejemplo se valida) |
| Memoria | R8 | `footprint` en `release` con Menlo y con una fuente de ligaduras; se anota en `memoria.md` | Pasa con una salvedad (FantasqueSansM: 73 MB y 30 MB, pico 115 MB; Menlo no se midió; ver `memoria.md`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local y la CI en verde) |

## Decisiones que necesito que apruebes
1. **`font-family` se aplica a medias aquí.** Hace falta elegir la fuente principal para ver ligaduras (ahora es Menlo fija y no hay Fira Code ni JetBrains Mono instaladas en esta máquina). El fallback, el aviso por familia inexistente en una lista y `+list-fonts` siguen en H5.3. La alternativa es adelantar todo H5.3, pero mezcla dos historias.
2. **JetBrains Mono Regular v2.304 en el repositorio**, en `crates/bamboo-font/tests/fonts/` con su `OFL.txt` (SIL OFL 1.1; el copyright no declara nombre reservado). Los tests de ligaduras la cargan con `Font::load_file`, así que no dependen de lo que esté instalado y corren también en la CI. Pesa 274 KB. Los tests del renderer se saltan, como el resto, si no hay GPU.
3. **Shaper: `harfrust`** (el sucesor mantenido de `rustybuzz`, ya previsto en [H1.2](../H1.2-text-grid/diseno.md)) y no el shaping de `swash`, que tiene menos cobertura de `GSUB`/`calt`. Añade una dependencia nueva.
4. **Sin caché de shaping por línea todavía.** Solo se shapean las filas con daño, que es lo que ya reconstruye el renderer. Si la medición de `footprint` o la CPU lo pide, se añade el LRU de [tipografia.md](../../tipografia.md#caché-de-shaping) en una historia aparte.
5. **La ligadura se dibuja cortada en trozos de celda** (cada trozo en una ranura), en vez de cambiar el shader para glifos de varias celdas. La clave del atlas pasa de ser el carácter a ser lo que muestra la celda (glifo y desplazamiento); como consecuencia los caracteres que la fuente no tiene comparten el glifo `.notdef` y una ranura. El shader y el formato de instancia no cambian; el coste es N ranuras por ligadura distinta. Con fuentes que dibujan la ligadura más allá de su caja, el exceso se recorta, como ya pasa con un glifo ancho.
6. **Bajo el cursor la ligadura no se rompe hasta H5.2.** El cursor se dibuja encima de las celdas como hasta ahora.
7. **Los runs se parten solo por la cara**, no por el color: dos colores dentro de una ligadura (`-` en rojo y `>` en verde) se dibujan como una ligadura con cada celda en su color, igual que Ghostty y kitty.
