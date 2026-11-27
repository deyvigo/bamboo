# Spec H5.2 — Edición con ligaduras

Historia: [incremento-05-tipografia.md](../../historias/incremento-05-tipografia.md#h52-edición-con-ligaduras)

**Estado: Verificada**

## Alcance
Con el cursor sobre una ligadura, esta se rompe: sus caracteres se dibujan sueltos, para ver y editar cada uno. `font-ligatures-cursor = break` lo hace y `keep` (defecto) mantiene la ligadura entera. Para que la selección parcial pueda hacer lo mismo cuando exista (H6.2), el renderer recibe un conjunto de *celdas donde la ligadura se rompe*: el cursor es el primer uso de ese conjunto, y la selección será el segundo. La clave se aplica en caliente (H4.2).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Selección con el ratón y que su borde parta una ligadura | H6.2. Aquí solo se construye y se prueba el mecanismo (R5); la prueba de extremo a extremo con la selección real se hace en H6.2 |
| Deshacer el shaping solo de los caracteres sueltos de una ligadura en otros contextos (por ejemplo, romper la ligadura de un texto bajo el cursor de otra fila) | No se hace: el cursor rompe solo la ligadura de su celda |
| Romper bajo el cursor cuando está oculto (`?25l`) | No rompe: sin cursor visible no hay nada que editar |

## Requisitos
- **R1** `font-ligatures-cursor` acepta `break` o `keep`, con `keep` por defecto. Cualquier otro valor se avisa (``expects break or keep``) y la clave queda como estaba. Sale en `bamboo +show-config`, en la plantilla de `--default` (con «se aplica al guardar») y se puede poner en un tema o en un archivo incluido; sale de las claves ignoradas sin aviso.
- **R2** Con `break`, si la celda del cursor pertenece a un glifo sustituido por el shaper (una ligadura o una alternativa contextual de H5.1), **todas** las celdas de ese glifo se dibujan como lo harían sin él. Las celdas de fuera de ese grupo no cambian.
- **R3** Con `keep` el dibujo es el de H5.1, esté donde esté el cursor.
- **R4** El cursor rompe mientras es visible para el terminal (no se oculta con `?25l`). No depende de la fase del parpadeo ni del foco: una ligadura no aparece y desaparece al parpadear ni al cambiar de ventana. Con el cursor hueco por falta de foco la ligadura sigue rota.
- **R5** El renderer admite un conjunto de celdas `(fila, columna)` donde la ligadura se rompe, además del cursor. Una celda del conjunto rompe el glifo sustituido al que pertenece, igual que R2. Con el conjunto vacío no cambia nada. Esta es la entrada que H6.2 usará para el borde de una selección.
- **R6** Al mover el cursor, o al cambiar el conjunto de R5, solo se reconstruyen las filas donde estaba y donde está ahora la celda que rompe; el atlas no se reconstruye, y los trozos de la ligadura rota y de la ligadura entera son los mismos que ya conocía el atlas (se reutilizan sus ranuras). Si el cursor solo parpadea, no se reconstruye ninguna fila (como hoy).
- **R7** Cambiar `font-ligatures-cursor` en caliente reconstruye solo la fila del cursor, sin tocar el atlas ni reiniciar el parpadeo.
- **R8** Sin ligaduras en la fuente (Menlo) o con `-liga, -calt`, el resultado es idéntico píxel a píxel al de H5.1 con cualquiera de las dos opciones.
- **R9** `configuracion.md` (cuyo defecto pasa de `break` a `keep`) y `tipografia.md` documentan la clave y que la selección parcial llega con H6.2, y `docs/ejemplos/bamboo.conf` sigue leyéndose sin avisos.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `font-ligatures-cursor = break` rompe la ligadura bajo el cursor | R2, R4 | Test del renderer (con `break` puesto, porque el defecto es `keep`) con la GPU y JetBrains Mono: con el cursor sobre `->`, `===` y `<!--` las celdas del grupo son las de la fila con `-liga, -calt`, y las de fuera no cambian | Pasa (test del renderer con JetBrains Mono: igual que con `-liga, -calt` en el grupo, la otra ligadura de la fila queda entera) |
| `keep` la mantiene | R3 | Test del renderer: con `keep` el frame es el mismo con el cursor dentro y fuera de la ligadura | Pasa (test del renderer; el defecto es `keep`) |
| La clave se valida y sale en la plantilla | R1 | Tests de `bamboo-config`: `break`, `keep`, el defecto, el valor inválido con su mensaje, `key =`, `+show-config` y la plantilla | Pasa (tests de `bamboo-config`: valores, defecto, mensaje, `key =`, `+show-config` y plantilla) |
| Las selecciones parciales rompen la ligadura afectada | R5 | Test del renderer: una celda del conjunto rompe el grupo al que pertenece; con el conjunto vacío no cambia nada. La prueba con la selección real queda en H6.2 | Pasa el mecanismo (test del renderer con `set_ligature_breaks`); H6.2 la selección real |
| Mover el cursor toca solo lo necesario | R6 | Test del renderer: al mover el cursor entre dos filas se reconstruyen esas dos y no el resto; el parpadeo no reconstruye ninguna; el atlas no se reconstruye | Pasa (test del renderer: dos filas al cambiar de fila, una al moverse dentro de la fila, ninguna con el parpadeo o el foco; el atlas no se reconstruye) |
| Cambiarla en caliente | R7 | Test de `Settings`/`diff` y del renderer: solo cambia la fila del cursor | Pasa (tests de `Settings`/`diff` y del renderer: solo la fila del cursor) |
| No cambia lo demás | R8 | Los tests de H5.1 siguen pasando sin tocarlos; test con Menlo del frame con `break` y `keep` | Pasa (los tests de H5.1 sin tocar; test con Menlo) |
| Se ve en la ventana real | R2, R4, R7 | Manual: con el cursor sobre `->` se ve `-` y `>` sueltos; al salir vuelve la ligadura; el parpadeo no la mueve; cambiar a `keep` y volver en caliente | Pasa (probado por el usuario en su ventana real) |
| Documentación y memoria | R9 | `configuracion.md`, `tipografia.md`, el ejemplo y `footprint` sin cambios respecto a H5.1 | Pasa en la documentación (`configuracion.md`, `tipografia.md` y el ejemplo, que se valida); `footprint` no se midió: el cambio no añade estructuras que crezcan con el uso (solo una lista de celdas, que es vacía con el defecto `keep`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local y la CI en verde) |

## Decisiones que necesito que apruebes
1. **Se rompe el grupo entero**, no solo el carácter bajo el cursor. Con el cursor sobre la `>` de `->` se dibujan `-` y `>` sueltos. Romper solo un carácter dejaría media flecha o un hueco en las fuentes que, como Fira Code y JetBrains Mono, dibujan el glifo del último carácter sobre los anteriores.
2. **Rompe mientras el cursor es visible, sin mirar el parpadeo ni el foco** (R4). La alternativa de romper solo en la fase encendida haría que la ligadura parpadee con el cursor.
3. **El criterio de la selección parcial se cumple aquí a nivel de mecanismo** (R5) y se completa en H6.2, porque hoy no hay selección. Lo anoto en la historia H6.2 para que no se pierda. Si prefieres no dejarlo a medias, la alternativa es mover ese CA entero a H6.2.
4. **Cómo se rompe: se vuelve a shapear el grupo suelto**, con las características apagadas, y el resto de la fila se shapea aparte (antes y después del grupo). Es más sencillo y más predecible que depender de rangos de características dentro de `harfrust`. El coste es que una alternativa contextual de un vecino que dependía de un carácter del grupo puede cambiar al romperlo; es raro y solo ocurre mientras el cursor está encima.
5. **Mover el cursor reconstruye las dos filas** (la de antes y la de ahora), sin comprobar antes si hay ligadura. Reconstruir una fila es barato y evita guardar qué filas tienen ligaduras.
6. **El defecto es `keep`** (decidido por el usuario; `configuracion.md` decía `break` y se corrige). Con el defecto el dibujo es el de H5.1 y el cursor no cuesta nada: romper es una elección.
