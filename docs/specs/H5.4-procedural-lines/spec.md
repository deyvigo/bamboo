# Spec H5.4 — Líneas, bloques y separadores

Historia: [incremento-05-tipografia.md](../../historias/incremento-05-tipografia.md#h54-líneas-y-separadores)

**Estado: Verificada**

## Alcance
Los caracteres de caja (`U+2500`–`U+257F`), los bloques (`U+2580`–`U+259F`) y los separadores de Powerline (`U+E0B0`–`U+E0B7`) se dibujan con código, no con el glifo de la fuente. Así encajan sin huecos entre celdas, en filas y en columnas, con cualquier fuente y a cualquier tamaño o interlineado: `tmux`, `htop`, `mc`, `vim` con marcos y las barras de estado ya no muestran costuras ni líneas partidas.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Los demás separadores de Powerline Extra (`U+E0B8`–`U+E0D7`: diagonales, llamas, pixelados) | Los sigue dibujando la fuente |
| Braille (`U+2800`–`U+28FF`), sextantes y octantes (`U+1FB00`…), y los símbolos de dibujo de terminales de `U+1FB00`–`U+1FBFF` | Más adelante |
| Una clave del `.conf` para apagarlo o para elegir el grosor de las líneas | No se hace (decisión 2) |
| El peso y el espaciado de la fuente | H5.5 |

## Requisitos
**Qué se dibuja**
- **R1** Los caracteres de `U+2500`–`U+259F` y `U+E0B0`–`U+E0B7` se dibujan con código aunque la fuente tenga glifo para ellos. Para ellos no se consulta la fuente: no se abre ninguna fuente de respaldo ni se pide nada al sistema, y no producen avisos de fuente.
- **R2** Cada uno ocupa exactamente una celda y su tinta llega al borde de la celda por donde se une: dos celdas vecinas con el mismo trazo se tocan sin hueco ni solape (la columna derecha de una y la izquierda de la siguiente son iguales, y lo mismo arriba y abajo), con cualquier tamaño de celda, interlineado y factor de escala.
- **R3** El color es el del texto de la celda, como cualquier glifo. El peso y la cursiva no los cambian: se dibujan igual en negrita y en cursiva. Los subrayados, el cursor y la selección actúan como sobre cualquier carácter.
- **R4** Un carácter dibujado con código no se une en ligaduras con sus vecinos (corta el *run* como un espacio) y no deja que un icono de la zona privada de la izquierda se extienda sobre su celda (H5.3: el icono solo sigue sobre una celda vacía).

**Líneas de caja** (`U+2500`–`U+257F`)
- **R5** Los trazos rectos, claros, gruesos y dobles, con todas sus uniones y combinaciones (`─ ━ │ ┃ ┌ ┏ ┼ ╋ ═ ║ ╔ ╬ ╞ ╤ ╪ ┝ ┿ ╀ ╊` y el resto del bloque): un brazo llega desde el centro hasta el borde, y en una esquina o un cruce los trazos se cubren sin dejar esquinas mordidas, también cuando mezclan grosores. En los dobles, las dos líneas de un brazo se separan por un hueco, y en una esquina o un cruce las líneas se unen como en el glifo del estándar (las interiores con las interiores, el hueco central de `╬` queda vacío).
- **R6** Los trazos discontinuos (`┄ ┅ ┆ ┇ ┈ ┉ ┊ ┋ ╌ ╍ ╎ ╏`: 2, 3 o 4 trazos) empiezan y acaban con medio hueco, de modo que dos celdas vecinas mantienen el ritmo.
- **R7** Las esquinas redondeadas (`╭ ╮ ╯ ╰`) son un cuarto de elipse que va del centro de un borde al centro del otro, con el grosor de una línea clara y suavizada. Las diagonales (`╱ ╲ ╳`) van de esquina a esquina de la celda, con el mismo grosor y suavizadas, de modo que dos celdas vecinas continúan la diagonal.
- **R8** Las líneas rectas caen en píxeles enteros (sin suavizar), centradas en la celda con el reparto que deje el redondeo; el grosor de una línea clara es la octava parte del ancho de la celda, redondeada y de al menos 1 píxel, y el de una gruesa, el doble. Una línea doble ocupa tres grosores claros (línea, hueco, línea).

**Bloques** (`U+2580`–`U+259F`)
- **R9** Las medias partes y los octavos (`▀ ▁ … █ ▉ … ▐ ▔ ▕`) y los cuadrantes (`▖ … ▟`) cubren exactamente la fracción de la celda, redondeada a píxeles enteros de modo que dos mitades complementarias (`▀▄`, `▌▐`, `▘▗…`) suman la celda sin hueco ni solape. `█` es la celda llena.
- **R10** Las sombras (`░ ▒ ▓`) son una cobertura uniforme del 25 %, 50 % y 75 % del color del texto.

**Separadores de Powerline** (`U+E0B0`–`U+E0B7`)
- **R11** Los triángulos rellenos (`U+E0B0` y `U+E0B2`) cubren la altura entera de la celda, con la punta en el centro del borde opuesto, suavizados. Las flechas huecas (`U+E0B1` y `U+E0B3`) son el contorno de ese triángulo, abierto por el lado plano y con el grosor de una línea clara. Los semicírculos rellenos (`U+E0B4` y `U+E0B6`) y huecos (`U+E0B5` y `U+E0B7`) son media elipse que toca los cuatro bordes que le corresponden, y los huecos tienen el grosor de una línea clara. Dos celdas seguidas arriba y abajo no tienen hueco (la punta de una celda y el borde de la de al lado coinciden).

**Rendimiento y memoria**
- **R12** Cada carácter se dibuja una vez y queda en el atlas como cualquier glifo: no hay estructuras ni texturas nuevas, el `footprint` no cambia y un frame sigue siendo un solo `draw`. Una pantalla llena de líneas (`htop`, `mc`) no reconstruye glifos al refrescar.

**Documentación**
- **R13** `tipografia.md` describe qué se dibuja con código, cómo se calcula el grosor y qué queda en la fuente. Se añade `scripts/boxes.sh` para verlo en la ventana.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Lo que se dibuja con código | R1, R4 | Tests de `bamboo-font`: un carácter del rango sale como una parte propia aunque la fuente lo tenga; no abre ninguna fuente de respaldo; corta una ligadura y no deja que un icono se extienda sobre él | Pasa (tests de `bamboo-font`: parte propia aunque la fuente lo tenga, sin respaldos ni consultas, corta ligaduras y no deja que un icono se extienda sobre él) |
| Encaje entre celdas | R2, R8 | Tests de píxeles de `bamboo-font` con celdas de varios tamaños: la columna derecha de `─` es igual que la izquierda; las filas de arriba y abajo de `│` llegan al borde; `┌ ┐ └ ┘` y `┼` se cubren sin hueco; el centro de `╬` está vacío | Pasa (tests de píxeles en tres tamaños de celda: los bordes de los 80 caracteres con brazos coinciden con los de la línea recta del mismo grosor) |
| Líneas rectas, mixtas y dobles | R5 | Tests: la tinta de los 80 caracteres rectos coincide con la descripción de brazos (comprueba qué lados tienen tinta y su grosor), también las mezclas de grosores y los dobles | Pasa (tests de grosor, esquinas, el hueco de `╬` y las esquinas dobles; la propiedad de los bordes cubre las mezclas) |
| Discontinuas, redondeadas y diagonales | R6, R7 | Tests: el número de trazos de cada discontinua, los extremos de cada arco en el centro de los bordes, la diagonal de `╱` pasa por las dos esquinas y `╳` es simétrica | Pasa (trazos de cada discontinua, ritmo en los bordes, arcos que enlazan con sus vecinos y diagonales de esquina a esquina) |
| Bloques y sombras | R9, R10 | Tests: la fracción de tinta de cada bloque, las mitades complementarias suman la celda, `█` está llena y las sombras tienen la cobertura pedida | Pasa (fracción de cada bloque, mitades y cuadrantes complementarios, sombras de 64, 128 y 191) |
| Powerline | R11 | Tests: el triángulo cubre la altura entera y la punta está en el centro del borde, las flechas son huecas, los semicírculos tocan los bordes | Pasa (área del triángulo y de los semicírculos, flechas huecas, simetría) |
| Se pinta con el color del texto y no cambia con el estilo | R3 | Test del renderer con la GPU: una celda `─` tiene el color del texto y la negrita y la cursiva dan los mismos píxeles | Pasa (test del renderer con la GPU: los mismos píxeles con negrita y cursiva) |
| Sin costuras en la rejilla | R2 | Test del renderer con la GPU: una fila de `─`, una columna de `│` y un cuadro `┌──┐ │ └──┘` no tienen píxeles de fondo en el borde de las celdas por donde se unen | Pasa (tests del renderer con la GPU: fila de `─`, columna de `│` y caja `┌──┐`) |
| Sin reconstruir al refrescar | R12 | Test del renderer: repetir el mismo frame no genera glifos nuevos en el atlas | Pasa (el mismo carácter comparte hueco y un redibujo no crea glifos) |
| Se ve en la ventana real | R2, R5, R7, R11 | Manual con `scripts/boxes.sh` y con `tmux`, `htop` o `mc`: sin costuras ni huecos, esquinas redondeadas, bloques y Powerline | Pasa (probado por el usuario con `scripts/boxes.sh`: líneas, esquinas, dobles, arcos, diagonales, bloques y Powerline sin huecos; `tmux`, `htop` y `mc` no están instalados, y `line-height` no se aplica hasta la H5.5, que deberá repetir la prueba con otro interlineado) |
| Documentación y memoria | R12, R13 | `tipografia.md`, `scripts/boxes.sh` y `footprint` sin cambios | Pasa (`tipografia.md`, `scripts/boxes.sh`; no hay estructuras nuevas, así que el `footprint` no cambia) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en local y CI en verde) |

## Decisiones que necesito que apruebes
1. **El rango.** Todo `U+2500`–`U+259F` (128 caracteres de caja y 32 de bloques) y los ocho primeros separadores de Powerline (`U+E0B0`–`U+E0B7`: triángulos, flechas y semicírculos). Quedan fuera las diagonales, llamas y pixelados de Powerline Extra, braille y los sextantes: los sigue dibujando la fuente. Las otras opciones eran solo caja y bloques, o incluir también `U+E0B8`–`U+E0BF`.
2. **Siempre con código y sin clave del `.conf`.** Se dibujan así aunque la fuente tenga glifo (el motivo de la historia es que encajen, y los glifos de las fuentes no lo garantizan), y no se puede elegir. Si alguien necesita el glifo de su fuente se añadiría una clave más adelante. Así lo hace también Ghostty.
3. **Grosor.** Una línea clara es la octava parte del ancho de la celda, redondeada y de al menos 1 píxel, y la gruesa es el doble. Es más simple y más estable que leerlo de la fuente, pero no se ajusta si la fuente tiene un trazo muy distinto.
4. **Sombras uniformes.** `░ ▒ ▓` son una cobertura del 25, 50 y 75 % y no una trama de puntos, porque el atlas es una máscara de cobertura y así no hay patrones que cambien con el tamaño. Se ven como un color mezclado con el fondo, no como una malla.
5. **Suavizado.** Las líneas rectas y los bloques van sin suavizar, en píxeles enteros (así encajan siempre); las diagonales, los arcos y los separadores de Powerline se suavizan.
