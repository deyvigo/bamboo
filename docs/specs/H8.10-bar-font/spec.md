# Spec H8.10 — Fuente de las barras

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h810-fuente-de-las-barras)

**Estado: Verificada**

## Alcance
Hoy la barra de pestañas y la barra lateral escriben con la fuente del terminal (p. ej. FantasqueSansM), una letra por celda. Los símbolos que Claude Code y otros programas ponen en el título (`✳`, `✻`, `●`) son más anchos que esa celda y se cortan por los lados. Con esta historia:

1. Las dos barras usan una **fuente propia**, por defecto la del sistema (SF Pro en macOS), como Ghostty.
2. Esa fuente se elige con una clave nueva, `bar-font-family`.
3. El texto de las barras se coloca **por el avance de cada glifo** (proporcional), no en celdas, y un glifo nunca se corta por el ancho de una celda.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Tamaño propio de la fuente de las barras | Sigue el del terminal, como ahora (decisión 4) |
| `tab-bar-height`, `tab-show-close-button` | H8.9 |
| El texto del terminal | No cambia |

## Requisitos

**Configuración (`bamboo-config`)**
- **R1** Clave nueva `bar-font-family`: `system` (por defecto) o un nombre de familia, buscado como `font-family`. Una familia que no existe se avisa en el log y se usa la del sistema. Se recarga en caliente.

**Fuente (`bamboo-font`, `bamboo-app`)**
- **R2** `system` es la fuente de interfaz del sistema: en macOS `/System/Library/Fonts/SFNS.ttf` (variable, con su eje `wght`); en Linux, la primera que exista de una lista de sans-serif comunes (Cantarell, Ubuntu, Noto Sans, DejaVu Sans). Si no hay ninguna, la del terminal.
- **R3** La fuente de las barras tiene su propia cadena de respaldo: lo que no tiene lo da el sistema, como en el terminal (H5.3). Las negritas (la letra del icono de la barra lateral) usan su peso negrita.
- **R4** El tamaño es el de ahora: el del terminal más 1 pt, dibujado al 85 % (H8.8 R9).

**Dibujo (`bamboo-render`)**
- **R5** Los títulos de las pestañas, los nombres y las letras de los iconos de la barra lateral, y el campo de renombrar se colocan con los avances del *shaping* (kerning incluido). El título se centra por su ancho real y, si no cabe, se corta con `…` en el último glifo que cabe entero.
- **R6** Cada glifo se rasteriza en el atlas de las barras con su ancho de tinta, hasta 2 em; nada se corta en el borde de una celda. Los emoji en color siguen yendo a su atlas de color, al alto de la línea.
- **R7** El campo de renombrar (H8.5) se mide igual: su cursor es un bloque del ancho de la letra en la que está (o de una celda al final), con esa letra invertida encima, y el texto se desplaza para que el cursor quepa.
- **R7b** En la barra lateral, el nombre va en negrita solo en la ventana activa, también mientras se renombra; en las demás, con el peso normal. La letra del icono sigue en negrita en todas (pedido del usuario tras probarla).
- **R8** El atajo de cada pestaña (`⌘1`) usa la misma fuente, a su tamaño de siempre y también proporcional; el `⌘`, el `+` y la `×` siguen siendo formas dibujadas.

**Documentación**
- **R9** Se actualizan `configuracion.md` (la clave), `interfaz.md`, `memoria.md`, la historia y la tabla de specs.

**Memoria**
- **R10** Una fuente más cargada (un archivo mapeado, no copiado) y los glifos que se usan en el atlas de las barras, que ya existe. El `footprint` no se midió, por decisión del usuario.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Fuente del sistema por defecto | R2–R4 | Test de `bamboo-font`: `system` carga SF Pro en macOS. Manual: pestañas y barra lateral con letra proporcional | Pasa |
| `bar-font-family` con recarga | R1 | Tests de `bamboo-config` (lectura, `system`, familia que no existe). Manual: cambiarla y guardar | Pasa |
| `✳`, `●` no se cortan | R5, R6 | Tests de `bamboo-font` (avances, negrita de una fuente variable, `✳ ✻ ●` enteros en su hueco) y de `bamboo-render` (centrado por el ancho real, `…` tras la última letra que cabe). Manual: Claude Code en una pestaña | Pasa |
| Negrita solo en la ventana activa | R7b | Tests de `bamboo-render`: letras de los iconos en negrita, nombres solo en la activa, también el campo de renombrar. Manual: varias ventanas en la barra lateral | Pasa |
| Renombrar sigue funcionando | R7 | Tests del campo: lo que muestra y dónde está el cursor, también con caracteres anchos. Manual: renombrar una pestaña y una ventana | Pasa |
| Documentación | R9 | Los archivos listados | Pasa |
| Memoria | R10 | `footprint` no medido, por decisión del usuario; `memoria.md` | Pasa (sin medir) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **Por defecto, la fuente del sistema** (SF Pro en macOS), como Ghostty y las apps nativas.
2. **Nombre de la clave: `bar-font-family`**, una sola para pestañas y barra lateral, con `system` como valor por defecto. Para volver a la fuente del terminal basta con poner su nombre.
3. **Texto proporcional**: con una fuente de interfaz, una letra por celda se vería espaciada. Por eso el texto de las barras pasa a colocarse por avances. Es la parte grande de la historia.
4. **El tamaño no se configura**: sigue al del terminal, como ahora. Se puede añadir `bar-font-size` más adelante.
5. **Historia nueva H8.10** en el incremento de pestañas (la barra lateral usa la misma fuente). La rama es `feat/bar-font`, desde `main`.
