# Spec H6.1 — Desplazamiento

Historia: [incremento-06-historial.md](../../historias/incremento-06-historial.md#h61-desplazamiento)

**Estado: Verificada**

## Alcance
Las líneas que salen por arriba de la pantalla principal se guardan en un historial y el usuario puede recorrerlo con la rueda, el trackpad y el teclado. Hoy el terminal descarta esas líneas. Esta historia pone el almacén más sencillo que sirve (una lista de filas recortadas con un tope de líneas), la vista desplazada, las cuatro acciones `scroll_up`, `scroll_down`, `scroll_to_top` y `scroll_to_bottom`, y la regla de qué hace la vista cuando llega salida nueva. Cómo se guarda el historial para gastar poca memoria es de la [H6.3](../../historias/incremento-06-historial.md#h63-historial-de-bajo-consumo), y el reacomodo al cambiar el ancho es de la H6.5.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Compresión LZ4, anillo de bloques y el tope en bytes `scrollback-limit` | H6.3 |
| Reflow de las líneas del historial al cambiar el ancho | H6.5 |
| Selección con el ratón, copiar y pegar | H6.2 |
| `keybind` configurable y la tabla de atajos por defecto; aquí solo hay cuatro atajos fijos (decisión 5) | Incremento 7 |
| `jump_to_prompt`, `search` y `clear_screen` | Incremento 7 y siguientes |
| Desplazamiento por píxeles, con la última línea cortada a medias (decisión 4) | No se hace |
| Una barra de desplazamiento visible | No se hace |
| `Shift` + rueda con el ratón reportado: sigue reservado (H3.4 R10) | H6.2 |
| Guardar en el historial lo que borra `CSI 2 J` | No se hace |

## Requisitos
**Qué se guarda**
- **R1** En la pantalla principal, cada fila que sale por arriba al desplazar la región de scroll se guarda en el historial, **solo si la región es la pantalla entera** (de la primera a la última fila). Con un margen de scroll parcial, o en la pantalla alternativa, las filas que salen no se guardan. Vale para el salto de línea, `IND`, `NEL` y `CSI S`.
- **R2** Cada fila guardada pierde las celdas del final que son iguales a una celda en blanco sin estilo; conserva las demás tal cual, con su índice de estilo (la tabla de estilos es de la sesión). El historial crece solo con lo que sale: no reserva memoria por adelantado.
- **R3** `scrollback-lines` (entero de 0 a 1 000 000, defecto `10000`) es el tope de filas: al pasarlo se descarta la más antigua. `0` desactiva el historial. La clave se aplica al guardar el archivo; bajar el tope descarta de inmediato las filas más antiguas que sobran, y subirlo no hace nada hasta que lleguen filas nuevas.
- **R4** `CSI 3 J` y `ESC c` vacían el historial y devuelven la vista al final.
- **R5** Al reducir las filas de la pantalla principal, las filas de arriba que se quitan para mantener visible el cursor van al historial, en orden. En la pantalla alternativa se descartan.

**La vista**
- **R6** El terminal tiene un desplazamiento de vista, `display_offset`, en filas desde el final: `0` es la pantalla en vivo y el máximo es el número de filas del historial. Con desplazamiento `k`, la fila `r` de la vista es la fila `len(historial) − k + r` del historial seguido de la pantalla; una fila guardada se ve en blanco más allá de su última celda y recortada si es más ancha que la pantalla.
- **R7** `scroll_up(n)` va hacia atrás `n` filas, `scroll_down(n)` hacia delante, `scroll_to_top()` al principio del historial y `scroll_to_bottom()` al final. Todas se recortan a `0..=len(historial)`, no hacen nada en la pantalla alternativa y solo dañan la pantalla si el desplazamiento cambia.
- **R8** Con el desplazamiento en `0`, la vista sigue la salida nueva. Con desplazamiento mayor que `0` (el usuario está leyendo), cada fila nueva que entra en el historial sube el desplazamiento en una, de modo que **lo que se lee no se mueve**; si el historial está lleno y descarta la más antigua, el desplazamiento se recorta al máximo. La salida que cambia la pantalla en vivo sin desplazarla no mueve la vista.
- **R9** Una tecla que se envía al shell (texto, `Enter`, flechas, `Ctrl`+letra…) devuelve primero la vista al final. Un modificador solo, las cuatro acciones de desplazamiento y el reporte de foco no lo hacen.
- **R10** Entrar en la pantalla alternativa devuelve la vista al final, y mientras dura no se ve el historial. Al salir, el historial está como estaba.
- **R11** Al cambiar el tamaño, el desplazamiento se recorta al historial que quede. Las filas guardadas no se reacomodan al cambiar el ancho (H6.5).

**Entrada**
- **R12** (decisión 4) En la pantalla principal y sin reporte de ratón, la rueda mueve la vista: arriba va hacia atrás. Una muesca de rueda (`LineDelta`) son 3 filas; el trackpad (`PixelDelta`) acumula el movimiento y mueve una fila por cada alto de celda recorrido, con el acumulador de H3.4 R12 (cambiar de dirección descarta el resto). Con el ratón reportado se sigue reportando (H3.4 R9) y en la pantalla alternativa sigue enviando flechas (H3.4 R11).
- **R13** (decisión 5) Atajos fijos, hasta que el incremento 7 los haga configurables: `shift`+`PageUp` y `shift`+`PageDown` son `scroll_up` y `scroll_down` de una página (filas − 1, mínimo 1); `cmd`+`Home` y `cmd`+`End` son `scroll_to_top` y `scroll_to_bottom`. Solo en la pantalla principal: no se envían al shell. En la alternativa se envían a la aplicación como hasta ahora (H3.4 R6).
- **R14** Las cuatro acciones son un tipo `ScrollAction` de `bamboo-input`, sin dependencia de winit, que la aplicación aplica al terminal; el incremento 7 lo conectará a `keybind`.

**Pantalla**
- **R15** El renderer dibuja la vista (R6): al cambiar el desplazamiento se dibujan de nuevo todas las filas. Con desplazamiento mayor que `0` no se dibuja el cursor (no hay ninguna celda suya a la vista). No hay estructuras ni texturas nuevas y un frame sigue siendo un solo `draw`.

**Memoria**
- **R16** El historial vacío no ocupa nada más que su cabecera; 10 000 filas de 40 caracteres ocupan lo que dicen sus celdas (8 bytes cada una) más una cabecera por fila, no `columnas × 8` cada una. Una fila llena de 200 columnas sí pesa 1,6 KB: el peor caso (10 000 × 200, unos 16 MB) lo baja la H6.3 con LZ4 hasta los 8 MB de su objetivo.

**Documentación**
- **R17** `configuracion.md` (`scrollback-lines`), `atajos.md` (los cuatro atajos fijos), `arquitectura.md` si hace falta y `scripts/scroll.sh` para verlo en la ventana.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Qué entra en el historial | R1, R5 | Tests de `bamboo-term`: el salto de línea, `IND`, `NEL` y `CSI S` con la región entera guardan la fila de arriba; con un margen parcial y en la pantalla alternativa no; reducir las filas las guarda en orden | Pasa (tests de `bamboo-term`: salto de línea, `IND`, `NEL` y `CSI S` con la región entera, un salto mayor que la pantalla, el margen parcial arriba y abajo, la pantalla alternativa y reducir las filas, también con la alternativa abierta) |
| Filas recortadas y tope | R2, R3 | Tests de `bamboo-term`: las celdas en blanco del final no se guardan y las demás sí, con su estilo; con tope N se conservan las últimas N; `0` no guarda; bajar el tope descarta; subirlo no cambia | Pasa (tests de `history.rs` y de `bamboo-term`: blancos del final, estilos, tope, `0`, bajar y subir el tope y el tope por defecto) |
| Vaciar | R4 | Tests: `CSI 3 J` y `ESC c` vacían el historial y ponen el desplazamiento en 0 | Pasa (tests de `bamboo-term`: `CSI 3 J` y `ESC c`; `CSI 2 J` no lo toca) |
| Acciones y límites | R7 | Tests: `scroll_up` y `scroll_down` suman y restan, se recortan en los dos extremos y no dañan si no cambian; `scroll_to_top` y `scroll_to_bottom`; no hacen nada en la pantalla alternativa | Pasa (tests de `bamboo-term`: las cuatro acciones, los dos extremos, el daño solo si se mueve y la pantalla alternativa) |
| La vista lee el historial | R6, R11 | Tests: con desplazamiento `k` la vista tiene las filas `len − k + r`; una fila corta se ve en blanco a la derecha y una ancha se recorta; el desplazamiento se recorta al cambiar el tamaño | Pasa (tests de `bamboo-term`: filas `len − k + r`, fila corta y ancha recortada, un ancho doble cortado y el desplazamiento tras cambiar de tamaño) |
| Seguir o quedarse | R8, R9, R10 | Tests: con 0 la vista sigue; con `k > 0` una fila nueva sube `k` y el texto no se mueve; con el historial lleno se recorta; entrar en la pantalla alternativa lo pone a 0 y al salir el historial sigue | Pasa (tests de `bamboo-term` de seguir, quedarse con salida nueva, el historial lleno y la pantalla alternativa; volver al final al teclear, probado a mano) |
| Rueda | R12 | Tests de `pointer.rs`: la rueda mueve la vista solo en la pantalla principal sin reporte; una muesca son 3 filas; el trackpad acumula; con reporte o en la alternativa se comporta como en H3.4 | Pasa (tests de `pointer.rs`: la rueda mueve el historial solo en la pantalla principal sin reporte, una muesca son 3 filas, el trackpad acumula, arriba va atrás y abajo adelante, y `apply_scroll` dice si movió; con reporte o en la alternativa la ruta de H3.4 no cambia) |
| Teclas | R9, R13, R14 | Tests de `bamboo-input` y `pointer.rs`: `shift`+`PageUp` y `PageDown`, `cmd`+`Home` y `End` dan su `ScrollAction` solo en la pantalla principal y, en la alternativa, siguen siendo los bytes de H3.4; una tecla de texto vuelve al final y un modificador solo no | Pasa (tests de `bamboo-input`: los cuatro atajos, la página de filas − 1 y mínimo 1, otras teclas y modificadores, la pantalla alternativa, donde `shift`+`PageUp` sigue siendo `ESC [ 5 ; 2 ~`; el volver al final al teclear está en `handle_key` y probado a mano) |
| Se dibuja la vista | R15 | Tests del renderer con la GPU: con desplazamiento `k` se ven las filas del historial, con sus colores; no se dibuja el cursor; volver a 0 dibuja la pantalla en vivo; mover la vista redibuja las filas sin reconstruir el atlas | Pasa (tests del renderer con la GPU: el historial se dibuja como lo haría la pantalla en vivo, una vista a medias, los colores, el cursor oculto y de vuelta, la salida nueva sin mover lo que se lee y 3 filas redibujadas sin reconstruir el atlas; no hay camino de dibujo nuevo, así que un frame sigue siendo un `draw`) |
| Configuración | R3 | Tests de `bamboo-config`: `scrollback-lines` con valores válidos, fuera de rango y vacío; plantilla y `+show-config`; sale de `PENDING` | Pasa (tests de `bamboo-config`: valores válidos, fuera de rango y no numéricos con su aviso, `key =` vacío, `+show-config` y plantilla; y de `Settings::diff`) |
| Memoria | R16 | Test de `dhat` en `bamboo-term`: historial vacío sin asignaciones, y 10 000 filas de 40 caracteres dentro de lo calculado; `footprint` registrado en [memoria.md](../../memoria.md) | Pasa (test de `dhat`: las filas cuestan sus celdas, las vacías su hueco y nada crece sobre el tope; `footprint` medido por el usuario: 36 MB en la lectura baja y 78 MB en la alta, pico 124 MB; una sola ronda) |
| Se ve en la ventana real | R6–R13 | Manual con `scripts/scroll.sh`, `cat` de un archivo largo y `vim`/`less` (pantalla alternativa): rueda, trackpad, los cuatro atajos, quedarse leyendo con salida nueva y volver al teclear | Pasa (probado por el usuario con `scripts/scroll.sh`: rueda, trackpad, `shift`+`fn`+flecha arriba y abajo como `PageUp` y `PageDown`, y `scripts/scroll.sh follow` leyendo atrás con salida nueva; `vim` y `less` no se anotaron por separado) |
| Documentación | R17 | `configuracion.md`, `atajos.md` y `scripts/scroll.sh` | Pasa (`configuracion.md`, `atajos.md` y `scripts/scroll.sh`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en local y CI en verde) |

## Decisiones que necesito que apruebes
1. **Un almacén sencillo ahora y el de bajo consumo en la H6.3.** Una lista de filas recortadas de las celdas en blanco del final, con un tope en líneas. Es lo mínimo para poder recorrer el historial y probarlo, y la H6.3 lo sustituye por el anillo con LZ4 y `scrollback-limit` sin cambiar la API de la vista. Coste: hasta la H6.3 el peor caso (10 000 filas llenas de 200 columnas) son unos 16 MB, el doble del presupuesto de 8 MB; con texto normal es mucho menos (R16). Recortar los blancos del final es un adelanto de un criterio de la H6.3, porque sin él casi todo el historial serían celdas vacías.
2. **Solo entra al historial lo que sale por arriba con la región entera.** Es lo que hacen `xterm` y los terminales modernos. Una aplicación que usa márgenes parciales (por ejemplo `tmux` con su barra, que además usa la pantalla alternativa) no llena el historial con el contenido de su panel.
3. **Quedarse leyendo y volver al teclear.** Con la vista desplazada, la salida nueva no mueve lo que lees (el desplazamiento sube con cada fila); al pulsar una tecla que va al shell se vuelve al final, como Ghostty y iTerm. Es mi lectura del CA "la vista vuelve al final salvo que el usuario esté leyendo historial". La alternativa es que la salida nueva devuelva siempre la vista al final, que impide leer mientras algo imprime.
4. **Rueda y trackpad, por filas.** Una muesca de rueda son 3 filas (como Ghostty) y el trackpad mueve una fila por cada alto de celda, con el acumulador de H3.4. No hay desplazamiento por píxeles: la línea de arriba nunca se ve cortada. El CA "scroll suave" se cumple en el sentido de que el trackpad no salta ni pierde movimiento fino, no en el de animar entre filas. El desplazamiento por píxeles obligaría a dibujar una fila de más y a mover el origen del grid, y puede hacerse más adelante.
5. **Cuatro atajos fijos hasta el incremento 7.** `shift`+`PageUp` y `PageDown` (una página), `cmd`+`Home` y `cmd`+`End` (principio y final), solo en la pantalla principal. No hay atajos para desplazar de línea en línea: lo cubre la rueda. En el incremento 7 pasan a ser `keybind` por defecto y el tipo `ScrollAction` ya estará listo.
6. **`scrollback-lines` se aplica ya.** Entero de 0 a 1 000 000, defecto 10 000, en caliente. La clave sigue en `docs/configuracion.md` pero hoy se ignora; sin ella el tope sería fijo en el código.
7. **Reducir filas manda las de arriba al historial (R5).** Hoy se descartan «porque no hay historial». Con él es lo natural, y evita perder texto al encoger la ventana; el reacomodo al ensanchar es de la H6.5.
