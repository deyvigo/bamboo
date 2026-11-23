# Spec H4.7 — Un solo velo de transparencia

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h47-un-solo-velo-de-transparencia)

**Estado: Verificada**

## Alcance
Con `background-opacity` menor que 1 se ve un corte entre la barra de título y el contenido: la barra es más transparente que el contenido. La causa es que el contenido lleva **dos velos**: el color de fondo de la ventana (el que ve la barra, H4.5 R15) y, encima, el fondo por defecto que dibuja el renderer con la misma opacidad. Apilados dan `1 - (1 - a)²` (con `a = 0,8`, 0,96) mientras que la barra solo tiene `a`.

El arreglo es que el renderer no pinte velo propio: el único velo es el color de la ventana, que cubre la barra y el contenido, y los dos quedan con la opacidad `a`.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Dibujar el contenido también bajo la barra de título (ventana de contenido a tamaño completo) | No se hace: obliga a desplazar la rejilla por la altura de la barra |
| Un velo distinto con la pantalla invertida (`?5`) | No se hace; R4 |
| Cambiar el desenfoque o el color de la barra | No cambian |

## Requisitos
- **R1** Con `background-opacity` menor que 1 y sin pantalla invertida, el fondo por defecto del contenido (las celdas sin fondo explícito, el margen del `window-padding-*` y el color con que se limpia la superficie) es **totalmente transparente** (alfa 0). El velo lo pone solo el color de la ventana, así que la barra y el contenido tienen la misma opacidad `a` y el mismo color.
- **R2** Se quedan opacos, como en H4.5 R5: el texto, los subrayados, los tachados, las celdas con fondo explícito, las celdas en vídeo inverso y el cursor. El borde suavizado del texto sigue sin halo (H4.5 R6): su alfa es la cobertura del glifo, de 0 a 1, y al componerlo sobre el color de la ventana da la mezcla correcta.
- **R3** Con `background-opacity = 1` todo es igual que hoy (H4.5 R8): los píxeles son idénticos, con alfa 255, y la superficie es opaca.
- **R4** Con la pantalla invertida (`?5`) y opacidad menor que 1, el fondo por defecto (ahora el color de texto) sigue llevando la opacidad `a`, como en H4.5 R4: el color de la ventana es el de `background` y no el invertido, así que ahí el velo del renderer es el que da el color. Puede verse más opaco que la barra mientras `?5` esté activo.
- **R5** Cambiar la opacidad, cruzar el 1 o activar y desactivar `?5` en caliente reconstruye las filas y el color de limpieza sin tocar el atlas de glifos, como en H4.5 R9.
- **R6** No cambian `OSC 11`, el desenfoque, el color de la barra, la memoria ni el rendimiento: un solo `draw` por frame, sin mezcla extra, y el cursor que parpadea no escribe nada.
- **R7** La opacidad que se ve en el contenido baja de `1 - (1 - a)²` a `a`. `configuracion.md` lo dice, con el ejemplo (con `0.8` el contenido se veía como 0,96), y que para el aspecto de antes basta subir un poco el valor.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El fondo por defecto es transparente | R1 | Tests de píxeles del renderer con la GPU: con `0.8` una celda vacía, el margen y la limpieza son `[0, 0, 0, 0]` | Pasa (test de píxeles con la GPU: margen y celda vacía a `[0, 0, 0, 0]`) |
| El contenido y la barra se ven igual | R1 | Test: un píxel de una celda vacía compuesto sobre el color de la ventana (`background` con alfa `a`) da exactamente ese color, el mismo que la barra | Pasa (test: el píxel compuesto sobre el color de la ventana da ese color) |
| Lo opaco sigue opaco, sin halo | R2 | Tests de H4.5 adaptados: el texto de cobertura total, `41`, `48;5;N`, el vídeo inverso, los subrayados y el cursor son opacos; el borde del texto va de 0 a 255 | Pasa (tests de H4.5 adaptados: texto, bordes sin halo, fondos de color, inverso, cursor, texto oculto) |
| Opacidad 1 es igual que hoy | R3 | Los tests de píxeles con `1` siguen pasando sin tocarlos | Pasa (los tests con opacidad 1 no se tocaron) |
| Pantalla invertida | R4 | Test: con `?5` el fondo por defecto tiene la opacidad pedida; al salir de `?5` vuelve a ser transparente | Pasa (con `?5` el fondo lleva la opacidad; al salir vuelve a alfa 0) |
| La recarga y `?5` en caliente | R5 | Tests del renderer: cambiar la opacidad y activar `?5` reconstruyen las filas sin tocar el atlas | Pasa (cruzar el 1 reconstruye las filas sin tocar el atlas; entre dos valores menores que 1 no reconstruye nada) |
| Se ve en la ventana real | R1, R7 | Manual con `background-opacity = 0.8` y `background-blur = 30`: no hay corte entre la barra y el contenido; cambiar los valores y volver a `1` en caliente | Pasa (probado por el usuario en su ventana real con `0.8` y desenfoque: ya no hay corte entre la barra y el contenido) |
| Documentación | R7 | `configuracion.md` y la nota en la spec de H4.5 | Pasa (`configuracion.md` y la nota en H4.5) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en local; falta la CI) |

## Decisiones que necesito que apruebes
1. **El arreglo va por el lado del contenido: el renderer deja de pintar su velo.** La alternativa, dibujar el contenido a tamaño completo también bajo la barra, se ve igual pero obliga a mover la rejilla por la altura de la barra y a vigilar su cambio de tamaño; esta cambia dos puntos del renderer.
2. **Consecuencia visible: el contenido se verá más transparente que hasta ahora** con el mismo valor (con `0.8`, de 0,96 a 0,8). Es el valor que el nombre de la clave promete; quien quiera el aspecto anterior sube un poco `background-opacity`.
3. **Con `?5` el velo del renderer se queda** (R4): la ventana sigue el `background` de la configuración (H4.5 R15), así que sin velo propio el fondo invertido no tendría color.
