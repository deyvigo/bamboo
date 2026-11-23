# Spec H2.4 — Animación del parpadeo del cursor

Historia: [incremento-02-colores-cursor.md](../../historias/incremento-02-colores-cursor.md#h24-animación-del-parpadeo-del-cursor)

**Estado: En curso**

## Alcance
Un segundo estilo de parpadeo, `expand`, como el de VS Code: en vez de apagarse y encenderse de golpe, el cursor se encoge hasta desaparecer desde su centro y vuelve a crecer. El estilo por defecto sigue siendo `blink` (encendido y apagado, como en H2.2). Hasta que exista el `.conf` el estilo es una constante.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Leer `cursor-blink-style` del `.conf` | Incremento 4 |
| Duración y curva de la transición configurables | Incremento 4 o más adelante |
| Parpadeo suave (*smooth*) con desvanecimiento | Más adelante: necesita color con transparencia, que hoy no tiene el cursor |
| Animar el movimiento del cursor entre celdas | Más adelante |

## Requisitos
- **R1** Hay dos estilos, `blink` y `expand`. El valor por defecto de la aplicación es `blink`, y con él todo se comporta y se dibuja exactamente como en H2.2.
- **R2** Con `expand`, cada cambio de fase del parpadeo (530 ms) dura una transición de 150 ms con curva suave (*ease in-out*): al encenderse el cursor crece desde cero hasta su tamaño completo, y al apagarse se encoge hasta cero. El resto de la fase el cursor queda quieto.
- **R3** El tamaño animado es una fracción entre 0 y 1 en pasos discretos (16). Con el bloque y la barra se anima el alto, centrado verticalmente en la celda; con el subrayado, el ancho, centrado horizontalmente (un subrayado no puede crecer a lo alto sin dejar de serlo). El contorno hueco (sin foco) no se anima.
- **R4** Con el cursor al tamaño completo (fase encendida quieta, cursor que no parpadea, o con `blink`) el resultado es idéntico píxel a píxel al de H2.2.
- **R5** Durante una transición se piden redibujados a la cadencia de la pantalla (~60 Hz); fuera de ella, la aplicación vuelve a dormir hasta el siguiente cambio de fase. Sin foco, con el cursor fijo u oculto no hay transiciones ni temporizador, como en H2.2.
- **R6** La animación **no sube ningún dato a la GPU**: los pasos viven ya construidos en el buffer del cursor (R8 de H2.2) y cada frame elige uno con el índice de instancia. El buffer se reescribe solo cuando cambia el cursor (posición, forma, foco o su fila), como hasta ahora; no se reconstruye ninguna fila.
- **R7** La actividad (tecla, salida, foco) pone el cursor al tamaño completo sin transición y reinicia el parpadeo, como en R11 de H2.2.
- **R8** La lógica de tiempo (fase, instante del último cambio, fracción en cada instante, si hay transición en marcha) es pura y se prueba con instantes sintéticos.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Con `blink` no cambia nada | R1, R4 | Los tests de píxeles de H2.2 siguen pasando sin tocarlos; con `expand` y el cursor al tamaño completo, el frame es idéntico al de `blink` para las tres formas | Pasa (los 75 tests de píxeles de H2.2 siguen pasando sin tocarlos; `expand` al tamaño completo es idéntico a `blink` para las tres formas y sin foco) |
| Estilo `expand`: la altura se anima | R2, R3 | Tests de píxeles fuera de pantalla: en pasos intermedios el bloque y la barra ocupan una banda centrada de la altura esperada y el resto de la celda queda con los colores normales; el subrayado ocupa un ancho centrado | Pasa (tests de píxeles: banda centrada del bloque y de la barra, ancho centrado del subrayado, el glifo bajo el bloque se conserva; el test falla si se rompe el *shader*) |
| Solo ocurre durante la transición | R2, R5 | Tests de la lógica de tiempo: la fracción es 0 o 1 fuera de las transiciones, crece de forma monótona dentro y `animating` es falso fuera | Pasa (tests del reloj: 1 o 0 fuera de la transición, creciente y entre 0 y 1 dentro, `animating` falso fuera) |
| La animación solo redibuja la celda del cursor | R6 | Test del renderer: cambiar el paso 16 veces seguidas deja los contadores de filas y de escrituras a cero; los píxeles fuera de la celda del cursor no cambian | Pasa (17 pasos de ida y 16 de vuelta dejan los contadores de filas y de escrituras a cero; solo cambia la celda del cursor) |
| Despierta solo cuando hace falta | R5, R7 | Tests de la lógica de tiempo: el plazo durante una transición es el siguiente frame y fuera de ella el siguiente cambio de fase, y la actividad cancela la transición | Pasa (tests del reloj: un frame cada 16 ms durante la transición, el siguiente cambio de fase fuera de ella, y la actividad cancela la transición) |
| Se ve en la ventana real | R2, R3 | Manual con la constante en `expand`: el cursor crece y se encoge desde el centro con las tres formas | Pasa (comprobado por el usuario en la ventana real; los cursores fijos no se animan) |
| CPU y memoria | R5, R6 | `footprint` y CPU con el cursor parpadeando en `expand`, registrados en [memoria.md](../../memoria.md) y comparados con `blink` (74 MB, ≈ 0,2 %) | Pasa (`release`, 30 s: `expand` 75 MB y +0,95 s de CPU, ≈ 3,2 % de un núcleo; `blink` 75 MB y +0,10 s, ≈ 0,3 %; ver memoria.md) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pendiente |

## Decisiones tomadas
1. **Transición de 150 ms con curva suave dentro de la fase de 530 ms (R2).** Es una impresión de VS Code, no una medida: se ajusta al ver el resultado y pasaría a configuración más adelante.
2. **El subrayado se anima en el ancho (R3).** Es la interpretación más cercana de "crece desde el centro" para una franja horizontal.
3. **Pasos preconstruidos en lugar de un valor por frame (R6).** Escribir un buffer por frame costó ~36 MB de `footprint` en H2.2 (ver su diseño); la animación no puede repetir ese coste.
