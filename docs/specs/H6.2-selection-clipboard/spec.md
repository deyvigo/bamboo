# Spec H6.2 — Selección y portapapeles

Historia: [incremento-06-historial.md](../../historias/incremento-06-historial.md#h62-selección-y-portapapeles)

**Estado: Verificada**

## Alcance
El usuario selecciona texto con el ratón (arrastre, doble clic para una palabra, triple clic para una línea), lo copia al portapapeles del sistema y pega desde él. La selección se ancla a las líneas del historial, así que sobrevive al desplazamiento de la vista (H6.1). El pegado respeta el modo de pegado entre corchetes (`?2004`) que pide la aplicación y avisa cuando el texto tiene varias líneas. Los bordes de la selección rompen la ligadura que parten (criterio heredado de [H5.2](../H5.2-ligature-break/spec.md)).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `keybind` configurable y las acciones `copy`, `paste` y `select_all` como acciones con nombre; aquí `cmd`+`c` y `cmd`+`v` son fijos (decisión 4) | Incremento 7 |
| `select_all` y seleccionar la salida del último comando | Incremento 7 y [integración zsh](../../integracion-zsh.md) |
| Selección rectangular (`alt`+arrastre) y crecer por palabras con `alt`+`shift`+flecha | Más adelante |
| Copiar al seleccionar (`copy-on-select`) y el portapapeles de selección de X11 | Más adelante |
| OSC 52 (la aplicación lee o escribe el portapapeles) | Más adelante |
| Arrastrar texto fuera de la ventana y soltar archivos | Más adelante |
| Desplazamiento automático con un temporizador al arrastrar fuera de la ventana (decisión 6) | Más adelante |
| Selección en la pantalla alternativa más allá de la pantalla visible | No aplica: no hay historial allí |

## Requisitos
**Modelo de la selección (`bamboo-term`)**
- **R1** `Terminal` guarda a lo más una selección: un punto de anclaje y un punto de extremo, cada uno una columna y una **línea absoluta** (un número que no cambia mientras la fila exista: el número de filas que el historial ha descartado más el índice en historial seguido de pantalla), y un tipo `Simple`, `Word` o `Line`. La selección no reserva memoria proporcional al contenido.
- **R2** Al desplazarse el texto (R1 de H6.1) o la vista, la selección sigue sobre las mismas líneas. Si el historial descarta filas, el extremo que quede antes de la primera fila viva se recorta a ella; si no queda ninguna fila viva, la selección desaparece.
- **R3** La selección se borra al enviar una tecla al shell (misma regla que R9 de H6.1), al cambiar de tamaño, al entrar o salir de la pantalla alternativa y con `CSI 3 J` o `ESC c`. La salida nueva no la borra, aunque cambie las celdas seleccionadas: lo que se copia es lo que hay en ese momento.
- **R4** Una selección `Simple` cubre desde el anclaje hasta el extremo en orden de lectura (las filas intermedias enteras). `Word` y `Line` se expanden a los límites de la palabra o de la fila de cada punto, y el arrastre sigue expandiendo por palabras o por filas.
- **R5** Una palabra es una racha de celdas cuyo carácter es alfanumérico o uno de `_-.~/:@%+#` (decisión 5); cualquier otro carácter (espacio, celda vacía, resto de signos) es una racha aparte del mismo tipo. Un carácter de ancho doble y su celda continuación cuentan como uno, y un borde de selección nunca cae en la celda continuación.

**Texto copiado (`bamboo-term`)**
- **R6** `Terminal::selection_text()` devuelve el texto de la selección: cada fila con sus celdas en blanco del final recortadas, unidas por `\n`, sin salto al final, sin las celdas continuación de los caracteres anchos y con los blancos intermedios como espacios. **Una fila a la que el texto llegó por el ancho de la pantalla** (el texto siguió en la fila de abajo al llegar a la última columna, no hubo un salto de línea) **se une a la siguiente tal cual: sin `\n` y sin recortar sus blancos**, de modo que una línea larga se copia como se escribió. Sin selección devuelve `None`. Lee del historial y de la pantalla, aunque la vista no los muestre.
- **R6a** (decisión 12) La última celda de una fila de la que el texto siguió en la de abajo lleva la marca `Cell::WRAPLINE`, que no cambia cómo se dibuja ni el tamaño de la celda (es un bit de `flags`). La marca se pone al escribir un carácter con el cursor a la espera de envolver, y cuando un carácter ancho no cabe en la última columna y pasa a la fila siguiente (la celda en blanco que deja lleva además `Cell::WRAP_PAD`, que la copia no cuenta como texto). Se quita al sobrescribir o borrar esa celda. Las filas guardadas en el historial la conservan. El reflow de la H6.5 podrá usarla para volver a envolver.

**Ratón (`bamboo-app`)**
- **R7** Sin reporte de ratón, o con reporte y `shift` pulsado (H3.4 R10), el botón izquierdo selecciona: pulsar fija el anclaje, arrastrar mueve el extremo y soltar deja la selección. Un clic sin arrastre borra la selección. Con reporte y sin `shift`, el ratón sigue yendo a la aplicación (H3.4) y no se selecciona.
- **R8** Clics repetidos (decisión 3): un segundo clic en la misma celda a menos de 400 ms del anterior es `Word`; un tercero, `Line`; un cuarto vuelve a empezar. Cambiar de celda, de botón o pasar el plazo reinicia la cuenta.
- **R9** En la pantalla alternativa se selecciona igual, pero solo con las filas de la pantalla. Arrastrar con el botón fuera de la zona de texto fija el extremo en la celda más cercana; arrastrar por encima o por debajo del texto desplaza la vista una fila por cada movimiento del ratón (decisión 6) y solo en la pantalla principal.
- **R10** La selección pide un frame solo si cambia. Soltar el botón fuera de la ventana termina el arrastre, como en H3.4 R13.

**Portapapeles (`bamboo-app`)**
- **R11** (decisión 4) `cmd`+`c` copia `selection_text()` al portapapeles del sistema si hay selección y no hace nada más; no envía nada al shell, y `ctrl`+`c` sigue siendo `^C`. `cmd`+`v` pega el texto del portapapeles. Los dos son fijos hasta el incremento 7 y funcionan también en la pantalla alternativa.
- **R12** El portapapeles es un tipo con una interfaz mínima (`get` y `set` de texto) para poder probar la lógica sin el sistema; el de verdad usa `arboard`. Un fallo del portapapeles (vacío, sin texto, error del sistema) se registra con `tracing::warn` y no hace nada más.

**Pegado (`bamboo-input` y `bamboo-app`)**
- **R13** `Terminal` guarda el modo de pegado entre corchetes (`?2004`) en `InputModes`; empieza desactivado y `ESC c` lo desactiva; cambiar de pantalla no lo toca.
- **R14** `bamboo-input` codifica un pegado en bytes: con `?2004` activado, `ESC [ 200 ~` + el texto + `ESC [ 201 ~`; sin él, el texto. En los dos casos el texto pierde los controles de C0 salvo tabulador, salto de línea y retorno, y la secuencia `ESC [ 201 ~` si aparece dentro (un pegado no puede cerrarse a sí mismo). Sin `?2004`, además, cada salto de línea (`\n` o `\r\n`) pasa a `\r`, que es lo que envía `Enter`; con él, el texto llega tal cual.
- **R15** Pegar devuelve la vista al final (R9 de H6.1) y borra la selección (R3).
- **R16** (decisión 7) `paste-warn-lines` (entero de 0 a 1 000 000, defecto `2`) es el número de líneas desde el que se pide confirmación antes de pegar; `0` la desactiva. Un texto tiene tantas líneas como saltos de línea más una, sin contar un salto al final. La confirmación solo se pide si el modo `?2004` está **desactivado**, porque con él la aplicación sabe distinguir un pegado de lo que se teclea. Se pide con un diálogo nativo con «Pegar» y «Cancelar»; cancelar no envía nada. La clave se aplica en caliente (H4.2).

**Pantalla (`bamboo-render`)**
- **R17** (decisión 8) `selection-background` (color; defecto: el `foreground` al 30 % sobre el `background`) sale de `PENDING` y se aplica en caliente. Las celdas seleccionadas se dibujan con ese fondo y conservan el color y el estilo de su texto; no hay estructuras ni texturas nuevas y un frame sigue siendo un solo `draw`. El renderer recibe la selección como rangos por fila de la vista visible; solo se dibujan de nuevo las filas cuyo rango cambia.
- **R18** El renderer rompe la ligadura que cruza un borde de la selección: un glifo sustituido que cubre a la vez una celda seleccionada y una no seleccionada se dibuja como caracteres sueltos (mecanismo de [H5.2 R5](../H5.2-ligature-break/spec.md), pero calculado por el renderer a partir de los rangos, no de celdas sueltas). Una ligadura entera dentro o entera fuera de la selección no se rompe. Con `font-ligatures-cursor = keep` esto no cambia: la clave solo gobierna el cursor.

**Memoria**
- **R19** La selección son dos puntos y un tipo; los rangos por fila del renderer son un `Vec` de un elemento por fila de la pantalla, que se reutiliza entre frames. El texto copiado se reserva solo al copiar y se libera al terminar. El `footprint` con una selección de la pantalla entera no cambia en más de un par de KB respecto a H6.1 (registrado en [memoria.md](../../memoria.md)).

**Teclado**
- **R21** (decisión 11) Con una selección, `shift`+`←`, `→`, `↑` y `↓` (sin otro modificador) mueven **el extremo libre** una celda o una fila y no se envían al programa; sin selección siguen su camino de siempre. Una selección de palabra o de línea pasa a ser simple con los límites que tenía y crece desde ahí. El extremo pasa al final de la fila siguiente al llegar al borde (`→` en la última columna va a la primera de la fila de abajo, y `←` en la primera a la última de la de arriba), un carácter ancho cuenta como una celda y el extremo no sale de las filas que existen. Si el extremo sale de lo que muestra la vista, esta se desplaza lo justo para verlo. Cruzar el ancla da la vuelta a la selección: el extremo pasa por encima de la celda del ancla y no se queda en ella, así que con el teclado la selección nunca queda vacía. Escribir cualquier otra tecla la borra, como en R3.

**Documentación**
- **R20** `configuracion.md` (`selection-background`, `paste-warn-lines`), `atajos.md` (`cmd`+`c`, `cmd`+`v`, las pulsaciones del ratón), `tipografia.md` (la selección y las ligaduras), `arquitectura.md` si hace falta, `docs/ejemplos/bamboo.conf` y `scripts/select.sh` para probarlo en la ventana. La historia H6.2 y la tabla de specs pasan a «Verificada» al terminar.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Modelo y expansión | R1, R4, R5 | Tests de `bamboo-term`: `Simple` en una fila, en varias y al revés; `Word` con letras, signos, espacios y un carácter ancho; `Line`; el arrastre expande por palabras y filas | Cumplido |
| La selección sigue el texto | R2, R3 | Tests de `bamboo-term`: al llegar salida nueva y subir las líneas, la selección cubre las mismas; el historial descarta y la selección se recorta o desaparece; se borra con tecla, tamaño, pantalla alternativa, `CSI 3 J` y `ESC c`, y no con salida nueva | Cumplido |
| Texto copiado | R6, R6a | Tests de `bamboo-term`: blancos del final recortados, filas unidas por `\n`, blancos intermedios, ancho doble, selección entre historial y pantalla y sin selección; una línea envuelta se copia sin `\n` y con sus blancos, un salto de línea tras una fila llena sí lleva `\n`, el ancho doble que no cupo no deja un espacio, el historial conserva la marca y sobrescribir la celda la quita | Cumplido |
| Gestos del ratón | R7–R10 | Tests de `pointer.rs` con la lógica separada de winit: arrastre, clic sin arrastre, doble y triple clic con el plazo y el cambio de celda, `shift` con reporte, sin selección con reporte, fuera de la zona de texto, desplazamiento al arrastrar fuera y daño solo si cambia | Cumplido |
| Portapapeles | R11, R12 | Tests de `bamboo-app` con un portapapeles falso: `cmd`+`c` con y sin selección, `cmd`+`v`, `ctrl`+`c` intacto, el fallo se ignora | Cumplido |
| Modo de pegado entre corchetes | R13, R14, R15 | Tests de `bamboo-term` (el modo, `ESC c`, cambio de pantalla) y de `bamboo-input` (con y sin `?2004`; controles; `ESC [ 201 ~` dentro; `\n`, `\r\n` y `\r`); el pegado vuelve la vista al final | Cumplido |
| Aviso de varias líneas | R16 | Tests de `bamboo-app`: el recuento de líneas con y sin salto final; con el umbral, con `0`, con `?2004` y sin él; cancelar no envía; la clave en `bamboo-config` con valores válidos, fuera de rango y vacío, plantilla y `+show-config`; en caliente | Cumplido |
| Se dibuja la selección | R17 | Tests del renderer con la GPU: las celdas seleccionadas tienen el color, el texto conserva el suyo, cambiar el rango redibuja solo sus filas, el color por defecto y `selection-background`; el frame sigue siendo un `draw`; `selection-background` sale de `PENDING` | Cumplido |
| Ligadura partida por el borde | R18 | Test del renderer con la GPU y una fuente con ligaduras (`->`): un borde que cae dentro del glifo lo rompe; una ligadura entera dentro o fuera no; sin selección no cambia nada | Cumplido |
| Memoria | R19 | Test de `dhat` en `bamboo-term`: seleccionar no asigna; `footprint` registrado en [memoria.md](../../memoria.md) | Cumplido |
| Crecer con el teclado | R21 | Tests de `bamboo-input` (`shift` con cada flecha y solo con `shift`) y de `bamboo-term`: una celda y una fila en cada sentido, el salto al cambiar de fila, el límite de las filas, palabra y línea que pasan a simples, cruzar el ancla, un carácter ancho, la vista que sigue al extremo y nada sin selección | Pasa (tests de `bamboo-input`: `shift` con cada flecha y con ningún otro modificador; y de `bamboo-term`: una celda y una fila en cada sentido, el salto de fila, los límites, palabra y línea que pasan a simples, pasar por encima del ancla, un carácter ancho y la vista que sigue al extremo) |
| Se ve en la ventana real | R7–R16, R18 | Manual con `scripts/select.sh`: arrastre, doble y triple clic, seleccionar y desplazarse, copiar y pegar en otra aplicación, pegado con `?2004` activado y desactivado, aviso con varias líneas, `vim` con `:set mouse=a` y `shift`+arrastre, y una selección que parte una ligadura | Cumplido |
| Documentación | R20 | `configuracion.md`, `atajos.md`, `tipografia.md`, `bamboo.conf` y `scripts/select.sh` | Pasa (`configuracion.md`, `atajos.md`, `tipografia.md`, `bamboo.conf` y `scripts/select.sh`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones que necesito que apruebes
1. **La selección se ancla a líneas absolutas, no a posiciones de pantalla.** Así sobrevive a la salida nueva y al desplazamiento de la vista, que es lo que permite seleccionar mientras lees el historial (H6.1 decisión 3). Coste: el historial cuenta cuántas filas ha descartado (un número). La alternativa, borrar la selección con cualquier desplazamiento, es más simple pero impide seleccionar más de una pantalla.
2. **La selección solo se borra por una acción del usuario o por algo que invalida las líneas** (R3), no por salida nueva. Ghostty y iTerm hacen lo mismo; `xterm` la borra al cambiar el texto, pero eso hace inútil seleccionar mientras algo imprime.
3. **Clics múltiples con un plazo fijo de 400 ms.** Palabra al segundo, línea al tercero, y vuelta a empezar al cuarto. No hay clave para el plazo; el sistema (`NSEvent.doubleClickInterval`) lo da en macOS y puede leerse más adelante.
4. **`cmd`+`c` y `cmd`+`v` fijos, como los de H6.1.** El incremento 7 los convierte en `keybind` por defecto de `copy` y `paste`. `cmd`+`c` sin selección no hace nada (no envía `^C`). `select_all` no está aquí: es una acción con nombre, del incremento 7.
5. **Qué es una palabra.** Alfanuméricos y `_-.~/:@%+#`, para que una ruta, una URL corta o un `--flag` se seleccione de un doble clic. Es el criterio de Ghostty, más generoso que el de `xterm`. No hay clave (`word-characters`): se añade si alguien la pide.
6. **Arrastrar fuera de la ventana desplaza una fila por movimiento del ratón, sin temporizador.** Un temporizador que siga desplazando con el ratón quieto necesita un tick propio en el bucle de eventos. Se deja para más adelante; con el movimiento basta para seleccionar más de una pantalla.
7. **El aviso solo con `?2004` desactivado, con diálogo nativo y `paste-warn-lines = 2`.** Si la aplicación pidió el pegado entre corchetes, ella distingue un pegado de lo que se teclea (la shell, `vim`), así que preguntar sería ruido. Sin el modo, pegar `rm -rf x\nls` ejecutaría la primera línea al instante, que es el riesgo que avisa. Un diálogo nativo (`NSAlert` por `objc2`, que ya es dependencia) evita construir una interfaz propia que el incremento 9 rehará. La clave es un número de líneas y no un booleano para poder subir el umbral. Hay que decidir si se prefiere un booleano (`paste-confirm = true`).
8. **`selection-background` con un valor por defecto calculado.** La documentación ya lo tenía sin valor; elijo el `foreground` al 30 % sobre el `background`, que se lee con cualquier tema. El texto seleccionado conserva su color (no hay `selection-foreground`, que se puede añadir después).
9. **El portapapeles con `arboard`**, como dice [arquitectura.md](../../arquitectura.md). Es una dependencia nueva de `bamboo-app`; la alternativa, hablar con `NSPasteboard` por `objc2`, evita la dependencia pero es más código `unsafe` para lo mismo. Solo texto plano: no se copia el estilo.
10. **El renderer calcula las ligaduras partidas a partir de los rangos de la selección** (R18) en lugar de recibir celdas sueltas con `set_ligature_breaks`. Con celdas sueltas no sabría decir si un glifo cruza el borde o cae entero dentro, y rompería de más. `set_ligature_breaks` se queda para otros usos.
11. **`shift`+flechas crece una celda o una fila, solo con una selección hecha.** Sin selección, `shift`+flecha sigue siendo del programa (la shell lo usa). Con `alt` se podría crecer por palabras, y `shift`+`Home`/`End` ir a los extremos de la fila; no lo pido aquí y se puede añadir después.
12. **Copiar une las filas que el terminal partió por el ancho.** Es lo que se espera de «copiar tal cual el texto»: una línea larga o una URL se pega entera, sin `\n` en los cortes de la pantalla. Para saberlo se guarda un bit en la última celda de cada fila envuelta (R6a). Lo único que cuesta es que `Cell::BLANK` ya no es la celda de esa posición: una fila envuelta se guarda entera en el historial aunque acabe en blancos.
