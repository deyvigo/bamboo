# Spec H5.3 — Fallback, emoji y CJK

Historia: [incremento-05-tipografia.md](../../historias/incremento-05-tipografia.md#h53-fallback-emoji-y-cjk)

**Estado: Verificada**

## Alcance
Tres cosas que juntas hacen que un prompt con iconos Nerd Font, emoji y texto CJK se vea bien:

- **A. Ancho doble.** El terminal sabe que los caracteres CJK y los emoji ocupan 2 celdas (con `unicode-width`) y el renderer los dibuja ocupando las dos.
- **B. Fallback y aviso.** Las líneas de `font-family` después de la primera son fuentes de respaldo, en orden; si ninguna tiene el carácter, se pide una fuente al sistema. Cada familia que no existe se avisa por su nombre.
- **C. Emoji en color.** Los glifos que son imágenes en color (Apple Color Emoji) van a un atlas de color aparte, que solo existe mientras haya alguno en pantalla.

Se implementa en ese orden, en tres PR con la misma spec. La spec pasa a *Verificada* cuando están las tres.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Caracteres de ancho cero y combinantes (`é` como `e` + U+0301): siguen ocupando su celda, como hoy | Una historia propia más adelante: guardar los combinantes junto a su base cambia el tamaño de `Cell` |
| Secuencias de emoji (banderas, ZWJ, selectores de variación `U+FE0E/FE0F`, tonos de piel) | Con los combinantes |
| Anchura de los caracteres de ancho ambiguo | Se tratan como de 1 celda; sin opción de configuración |
| Seleccionar y copiar caracteres anchos | H6.2 |
| `font-weight`, `line-height`, `letter-spacing` | H5.5 |
| Box drawing y Powerline procedurales | H5.4 |
| Un mapa de caracteres a fuentes por configuración (`font-codepoint-map`) | Más adelante |
| Texto bidireccional y escrituras que necesitan shaping complejo | Más adelante |

## Requisitos

**A. Ancho doble (`bamboo-term`, `bamboo-render`)**
- **R1** El ancho de un carácter se calcula con `unicode-width`: 2 es ancho doble; 0 y 1 ocupan una celda, como hoy (R-fuera de alcance de los combinantes).
- **R2** `Cell` gana dos flags, `WIDE` (la mitad izquierda, que guarda el carácter) y `SPACER` (la derecha, con un espacio y el mismo estilo). `Cell` sigue midiendo 8 bytes. Imprimir un carácter ancho en la columna `c` escribe las dos celdas y avanza el cursor 2; si eso llega al borde derecho queda el *pending wrap* de siempre.
- **R3** Un carácter ancho en la última columna: con auto-wrap la celda se deja en blanco y el carácter se imprime al principio de la línea siguiente; sin auto-wrap no se imprime (se descarta) y el cursor no se mueve.
- **R4** Nunca queda una mitad huérfana: escribir un carácter (ancho o no) sobre una de las dos mitades, `ECH`, `EL`, `ED`, `ICH`, `DCH` y el borrado selectivo que corten un par dejan la otra mitad en blanco, con el estilo del borrado. Redimensionar las columnas de modo que el recorte corte un par deja en blanco la mitad que queda.
- **R5** El movimiento del cursor, los márgenes, las regiones de scroll, `DECSC`/`DECRC` y los informes de posición cuentan celdas, no caracteres: no cambian. Todo lo que daña filas sigue dañando la fila entera.
- **R6** El renderer dibuja un carácter ancho como un solo glifo repartido en las dos celdas, igual que una ligadura (H5.1): se rasteriza una vez, se corta por celda y cada celda conserva su fondo y sus colores. La tinta del glifo no se recorta a una celda sino a las dos. Sin caracteres anchos el dibujo es idéntico al de H5.2.
- **R7** El cursor sobre una mitad de un carácter ancho (la izquierda o la derecha) cubre las dos celdas: bloque y subrayado en las dos, hueco como un solo contorno alrededor del par, y la barra en el borde izquierdo del par. Con `cursor-blink-style = expand` el cursor sobre un carácter ancho parpadea sin la animación de encogerse (el resto del tiempo es igual que antes).
- **R8** La rotura de ligaduras bajo el cursor (H5.2) no cambia por esto: un carácter ancho no es una ligadura.

**B. Fallback y aviso (`bamboo-font`, `bamboo-app`)**
- **R9** Orden de búsqueda de un carácter: la fuente principal (la primera `font-family`, o Menlo), las demás `font-family` en el orden del archivo y por último una fuente que dé el sistema (CoreText). Se usa la primera que tenga un glifo para el carácter. Si ninguna lo tiene se dibuja el `.notdef` de la principal, como hoy.
- **R10** Las fuentes de respaldo se abren la primera vez que hace falta un carácter que la anterior no tiene, y se conservan mientras no cambie `font-family`. Una sesión que no necesita respaldo no abre ninguna: la memoria es la de H5.2.
- **R11** Una fuente de respaldo se dibuja con el mismo tamaño en píxeles y sobre la línea base de la principal, sin cambiar el tamaño de la celda. Su glifo se recorta a la celda, o al par si es ancho; la excepción son los iconos de la zona privada (Nerd Font), más anchos que una celda, que siguen sobre la celda siguiente si está vacía. Cada fuente de respaldo de `font-family` usa sus propias caras de negrita y cursiva si las tiene, y la regular si no; la que da el sistema usa una sola cara.
- **R12** Un run se divide en tramos por fuente: las ligaduras no se forman entre fuentes distintas, y cada tramo se shapea con las características configuradas (los de una fuente que da el sistema no llevan características: cada carácter es su glifo). Los glifos llevan la fuente de la que son (`Part` gana un índice de fuente) y el atlas los distingue.
- **R13** Cada familia de `font-family` que no existe se avisa por su nombre en el log (`font family not found`). El título de la ventana solo avisa de las que iban antes de la fuente que se usó como principal (si la primera existe, no hay aviso aunque falte una de respaldo; si ninguna existe, las nombra todas), con `Bamboo: font family not found: X`, o `Bamboo: fonts not found: A, B` con varias; no cuenta como error de configuración ni manda a `+validate-config`, que no los conoce, y si hay errores de configuración se añade a su texto después de un `;`. Se avisa al arrancar y en cada recarga que cambia las familias; las que sí existen no avisan. Una familia inexistente no impide arrancar y se salta en la búsqueda.
- **R14** `bamboo +list-fonts` imprime los nombres de familia disponibles (las del sistema y las del usuario), uno por línea, ordenados y sin repetir.
- **R15** La fuente por defecto (Menlo, sin `font-family`) también tiene respaldo: el sistema da un glifo para CJK, símbolos y emoji.

**C. Emoji en color (`bamboo-render`, `grid.wgsl`)**
- **R16** Un glifo de una fuente que el sistema da y que es de color (la marca `kCTFontColorGlyphsTrait` de CoreText: Apple Color Emoji) se rasteriza a RGBA con CoreText y va a un atlas de color aparte. El atlas de color se crea con el primer glifo en color; mientras no hay ninguno, en su lugar hay una textura de 1×1 y no se sube nada.
- **R17** La imagen en color se escala para caber en el par de celdas (2 celdas de ancho por una de alto, manteniendo la proporción, centrada sobre la línea base) y se reparte en trozos por celda, como R6. Un glifo en color de una sola celda se escala a una celda.
- **R18** El color de primer plano no afecta a un glifo en color; el fondo de la celda y el subrayado sí se dibujan. La opacidad del fondo (H4.5) no cambia.
- **R19** La instancia de celda marca con un bit del número de ranura que el glifo está en el atlas de color. El formato de instancia no cambia de tamaño. El atlas de color tiene la misma política que el de máscara: empieza en 512×512 y se vacía si se llena.
- **R20** Un glifo en color sin color (la fuente no lo trae) se trata como uno normal.

**Documentación**
- **R21** `configuracion.md` y `tipografia.md` describen el fallback, el aviso, `+list-fonts` y los límites (combinantes, secuencias de emoji); el ejemplo sigue leyéndose sin avisos.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Los caracteres de doble ancho ocupan 2 celdas | R1 a R5 | Tests de `bamboo-term`: imprimir CJK y emoji, el borde derecho con y sin auto-wrap, sobrescribir cada mitad, `ECH`/`EL`/`ED`/`ICH`/`DCH`, el borrado selectivo y el redimensionado; `Cell` mide 8 bytes | Pasa (22 tests de `bamboo-term`; `Cell` sigue midiendo 8 bytes) — fase A |
| Se dibujan ocupando las dos celdas | R6, R8 | Test del renderer con la GPU: un carácter CJK es un glifo repartido en dos celdas (las dos tienen tinta, la unión es el glifo entero, la tinta no se recorta a una celda); sin anchos, los frames son los de H5.2 | Pasa (tests de `bamboo-font` y del renderer con la GPU y Arial Unicode; los de H5.2 sin tocar) — fase A |
| El cursor cubre el par | R7 | Test del renderer: bloque, subrayado, barra y hueco sobre una y otra mitad; con `expand` no se anima | Pasa (tests del renderer: bloque, subrayado, barra, hueco y `expand`) — fase A |
| El orden de `font-family` define el fallback; luego el sistema | R9 a R12, R15 | Tests de `bamboo-font`: un carácter que la principal no tiene sale de la primera respaldo que lo tiene, no de la siguiente; si ninguna, del sistema; si ninguna, `.notdef`; una fuente de respaldo no se abre hasta que hace falta; el run se parte por fuente | Pasa (tests de `bamboo-font` y del renderer con la GPU) — fase B |
| Aviso claro si una familia no existe | R13 | Tests de `Settings`/`app`: cada familia ausente se registra con su nombre y el título solo nombra las anteriores a la principal, se repite solo cuando cambian las familias; el título las nombra | Pasa (tests de `Settings`, `Font::load_families` y el título) — fase B; probado por el usuario en su ventana real (familia inexistente y `scripts/wide.sh`) |
| `+list-fonts` | R14 | Test: la salida está ordenada, sin repetidos, y contiene `Menlo` | Pasa (tests de `bamboo-font` y de los comandos) — fase B |
| Los emoji salen en color | R16 a R20 | Test del renderer con la GPU: un emoji tiene píxeles de más de un tono que no son el primer plano ni el fondo; sin emoji no se sube nada al atlas de color; el color de primer plano no lo altera | Pasa (tests de `bamboo-font`, de `system` y del renderer con la GPU) — fase C |
| El atlas de color solo existe con emoji | R16, R19 | Test: antes del primer emoji el atlas de color es la textura de 1×1 y el contador de subidas es 0; tras el primero, existe y reutiliza sus ranuras | Pasa (tests del renderer: sin emoji no existe, con emoji tiene 2 ranuras y las reutiliza, vuelve a la textura pequeña con otra fuente, se vacía al llenarse) — fase C |
| Se ve en la ventana real | R6, R7, R9, R13, R16 | Manual con `scripts/wide.sh` (alineación, CJK, emoji, iconos Nerd Font, el borde derecho, sobrescribir mitades y el cursor sobre un par) y una familia que no existe | Pasa (probado por el usuario en su ventana real con `scripts/wide.sh`: alineación, CJK, hangul, emoji en color, iconos Nerd Font, el borde derecho, mitades sobrescritas, el cursor sobre un par y una familia que no existe) — fases A, B y C |
| Documentación y memoria | R10, R21 | `configuracion.md`, `tipografia.md`, el ejemplo; `footprint` sin emoji (igual que H5.2) y con emoji (≤ 40 MB de objetivo del incremento) | Pasa (`configuracion.md`, `tipografia.md` y `memoria.md`; `footprint` con y sin emoji: 34 y 76 MB con la terminal recién abierta, 38 y 80 MB con el script terminado y los emoji en la ventana, una ronda sin comparar contra `main`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde en las tres fases) |

## Decisiones que necesito que apruebes
1. **Tres PR con una sola spec** (A ancho doble, B fallback y aviso, C emoji en color), y la spec pasa a *Verificada* al final. La H5.3 mezcla tres cosas grandes; la alternativa es partirla en tres historias, pero eso renumera el incremento.
2. **El respaldo del sistema se pide a CoreText** (`CTFontCreateForString`, con `objc2`), no con una lista fija de rutas. La lista fija es más simple y se prueba igual, pero se rompe cuando Apple mueve las fuentes de sitio (por ejemplo, `PingFang` ya no está en `/System/Library/Fonts` en esta máquina). Es una dependencia nueva (`objc2-core-text`). La primera tarea es una sonda para confirmar que sirve; si no, vuelvo a la lista fija y lo anoto aquí.
   - **Resultado de la sonda (fase B):** CoreText sirve para *elegir* la fuente (da CJK, hangul, tailandés y emoji, y devuelve `LastResort` cuando nadie tiene el carácter, que se toma como «ninguna»), pero en esta máquina (macOS 26) los archivos de las fuentes CJK del sistema (`PingFangUI.ttc`) no tienen tablas `glyf` ni `CFF`: guardan los contornos en un formato propio de Apple que ni `swash` ni `harfrust` leen. Por eso el respaldo del sistema también se **dibuja con CoreText** (`CTFontDrawGlyphs` sobre un contexto de bitmap de solo alfa, que recorta a la celda o al par) en lugar de abrir el archivo. Añade `objc2-core-graphics` y mantiene el resto del diseño; las fuentes de `font-family` siguen leyéndose del archivo con `swash`. Consecuencia para la fase C: el emoji en color también puede dibujarse así.
3. **Los combinantes y las secuencias de emoji quedan fuera**: siguen ocupando una celda cada uno, como hoy. Soportarlos bien exige guardar varios caracteres por celda, lo que cambia `Cell`, y eso merece su propia spec.
4. **El cursor sobre un carácter ancho cubre el par, y con `expand` no se anima** (R7). Animar el par exigiría pasos de animación nuevos en el shader; el parpadeo se mantiene.
5. **Un carácter ancho en la última columna hace wrap** con auto-wrap y se descarta sin él (R3), como xterm.
6. **El aviso de familia ausente sale también en el título de la ventana**, con el mecanismo de H4.3 (R13), no solo en el log, porque el criterio pide un aviso «claro». Cuesta unas pocas líneas.
7. **`bamboo +list-fonts` entra en esta historia** (R14): [tipografia.md](../../tipografia.md) y H4.1 lo prometen para el incremento 5 y reutiliza la búsqueda de familias de H5.1. Si prefieres aplazarlo, se quita R14 y se borra la mención de `tipografia.md`.
8. **Los glifos en color ignoran el color de primer plano y se escalan al par** (R17, R18). Un emoji de Apple viene a 160 px; se reduce para que quepa en 2 celdas de ancho y 1 de alto.
9. **`scripts/wide.sh` imprime los caracteres anchos para probar a mano**, porque el pegado no existe hasta la H6.2: pares de líneas que deben alinear sus barras, CJK, hangul, emoji, símbolos, iconos Nerd Font, ligaduras junto a anchos, el borde derecho, sobrescribir mitades con `ECH`/`ICH`/`DCH` y el cursor sobre un par. Ya está en el repositorio.
10. **Los tests de CJK y emoji usan las fuentes del sistema** (Apple Color Emoji, Hiragino o Arial Unicode) y se saltan si no están; no se añade ninguna fuente CJK al repositorio (pesan decenas de MB). La CI de macOS las tiene; los tests de `Cell`, del terminal y de los avisos no dependen de fuentes.
