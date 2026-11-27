# Spec H5.5 — Métricas de fuente

Historia: [incremento-05-tipografia.md](../../historias/incremento-05-tipografia.md#h55-métricas-de-fuente)

**Estado: Verificada**

## Alcance
Las claves `line-height`, `letter-spacing`, `font-weight` y `font-weight-bold` dejan de ignorarse. Cambian el tamaño de la celda (y con él las filas y columnas del terminal y del PTY) y el peso con que se dibuja el texto normal y el de la negrita, incluida la negrita real de las fuentes variables. Todo se aplica al guardar el archivo, sin reiniciar.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Pesos y negrita de la fuente que da el sistema (CoreText): sigue con una sola cara | Sin fecha (límite de H5.3) |
| Ejes variables que no sean `wght` (`wdth`, `slnt`, `opsz`) y `font-variation-settings` | No se hace |
| Negrita sintética (engrosar el trazo) para familias sin cara bold | No se hace: sin cara, se dibuja el peso que hay |
| Ajustar por separado la altura de la celda y la posición de la línea base, o el subrayado | No se hace (decisión 2) |

## Requisitos
**Configuración**
- **R1** `line-height` es un número de 0.5 a 3 (defecto `1`): multiplica la altura natural de la celda. `letter-spacing` es un número de −10 a 50 (defecto `0`): suma ese ancho a cada celda, en puntos y escalado con la pantalla como `font-size`. Fuera de rango, o algo que no es un número, se avisa como cualquier clave inválida (con el rango en el mensaje) y se queda el valor anterior.
- **R2** `font-weight` y `font-weight-bold` aceptan un nombre (`thin` 100, `extralight` 200, `light` 300, `regular` 400, `medium` 500, `semibold` 600, `bold` 700, `extrabold` 800, `black` 900) o un entero de 1 a 1000. Los defectos son `regular` y `bold`. `key =` vacío restablece el defecto.
- **R3** Las cuatro claves salen de `PENDING`, aparecen en la plantilla, en `+show-config` y en `+validate-config`, y se aplican en caliente.

**Tamaño de la celda**
- **R4** La altura de la celda es `round(altura_natural × line-height)` (mínimo 1 píxel) y el ancho es `ancho_natural + round(letter-spacing × escala)` (mínimo 1 píxel). Con los valores por defecto la celda es la misma que antes de esta historia.
- **R5** El exceso o la falta de altura se reparte por igual arriba y abajo: la línea base baja `round((alto_nuevo − alto_natural) / 2)` píxeles (sube si es negativo, sin pasar de los bordes de la celda). El exceso de ancho se reparte por igual a izquierda y derecha: cada glifo se desplaza `round(extra / 2)` píxeles. Un glifo que no cabe en la celda se recorta en su borde, como hoy.
- **R6** Los caracteres dibujados con código (H5.4) llenan la celda nueva y siguen sin costuras con cualquier `line-height` y `letter-spacing`; los pares anchos (H5.3) ocupan dos celdas nuevas; el cursor, los subrayados y las ligaduras usan la celda nueva.
- **R7** Al cambiar `line-height`, `letter-spacing` o `font-size`, la ventana mantiene su tamaño y las filas y columnas se recalculan con la celda nueva: el terminal, el renderer y el PTY (`TIOCSWINSZ`, con los píxeles de la celda) reciben el mismo tamaño y, si cambia, el shell recibe `SIGWINCH`. Si no cambia el número de filas ni de columnas, no se redimensiona nada.

**Peso**
- **R8** Cada una de las cuatro caras (normal, negrita, cursiva, negrita cursiva) se resuelve con su peso: `font-weight` para las normales y `font-weight-bold` para las de negrita.
  - **Fuente variable** con eje `wght`: se dibuja y se shapea con ese eje fijado al peso pedido, recortado al rango del eje.
  - **Fuente estática**: se elige, entre las caras de la familia del mismo estilo (cursiva o no), la de peso más cercano al pedido; en un empate, la más pesada. Se tienen en cuenta todos los pesos de la familia, no solo regular y negrita.
  - Si la familia no tiene cara cursiva se sigue usando la normal, como hoy.
- **R9** Con los valores por defecto una fuente estática se dibuja igual que antes de esta historia. Una variable cuyo peso por defecto no sea 400 pasa a dibujarse con `wght` 400 en el texto normal y 700 en la negrita.
- **R10** La métrica de la celda no depende del peso: se calcula con la cara normal con su peso de `font-weight`, y el ancho es el de la `M`. En una fuente monoespaciada el ancho es el mismo en todos los pesos; si una cara de otro peso tiene un avance distinto, su glifo se dibuja en la celda sin cambiarla.
- **R11** Las familias de respaldo (`font-family` con varias) usan los mismos pesos con las mismas reglas. La fuente del sistema (CoreText) no cambia.

**Caliente y memoria**
- **R12** Cambiar solo el peso vacía el atlas y vuelve a shapear las filas, sin reconstruir el atlas ni tocar el terminal ni el PTY. Cambiar `line-height` o `letter-spacing` reconstruye el atlas con la celda nueva, como un cambio de `font-size`. Cambiar otra clave no toca nada de esto.
- **R13** Las variaciones no abren archivos nuevos ni guardan copias de las fuentes: el atlas sigue siendo uno y un frame sigue siendo un solo `draw`. El `footprint` no cambia salvo por el tamaño de la celda.

**Documentación**
- **R14** `configuracion.md` y `tipografia.md` describen las cuatro claves, sus rangos y su efecto, y quitan el límite de la negrita de las fuentes variables.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Las claves se leen y se validan | R1, R2, R3 | Tests de `bamboo-config`: valores válidos, nombres y enteros de peso, fuera de rango y no numérico (avisan con el rango y conservan el valor), `key =` vacío, plantilla y `+show-config` | Pasa (tests de `bamboo-config`: nombres y enteros de 1 a 1000, fuera de rango y no numéricos con su aviso, `key =` vacío, `+show-config` y plantilla) |
| Tamaño de la celda | R4, R5 | Tests de `bamboo-font` con Menlo: con los defectos la celda no cambia; con `line-height` 1.5 la altura es la redondeada y la línea base baja la mitad; con `letter-spacing` 2 el ancho suma 2 y el glifo se desplaza 1 | Pasa (tests de `bamboo-font`: defectos, `line-height` 1.5 y 0.5, `letter-spacing` positivo, negativo y mínimo de 1 píxel, y que el ajuste sobrevive a un cambio de tamaño) |
| Líneas, anchos y cursor con otra celda | R6 | Tests del renderer con la GPU: una fila de `─` y una columna de `│` sin costuras con `line-height` 1.4 y `letter-spacing` 3; un par ancho ocupa dos celdas nuevas | Pasa en parte (tests con la GPU: una caja `┌───┐` sin costuras con `line-height` 1.4, 0.8 y 2 y `letter-spacing` 3, −1 y 0, y texto y cursor en la celda ajustada; el par ancho no tiene test propio con celda ajustada) |
| Filas y columnas en caliente | R7 | Tests de `bamboo-app`: un cambio de `line-height` recalcula el tamaño del terminal, del renderer y del PTY con los píxeles de la celda, y no redimensiona si el número de celdas no cambia | Pasa en parte (`Settings::diff` separa `font_metrics` y `grid_dimensions` da menos filas y columnas con la celda ajustada; el recorrido de `apply_settings` hasta el PTY usa la ventana y se prueba a mano) |
| Peso de una fuente variable | R8, R9 | Test de `bamboo-font` con `SFNSMono` (variable): más tinta con `font-weight` 700 que con 300; la negrita con `font-weight-bold` 400 tiene la tinta de la normal | Pasa (tests de `bamboo-font` con `SFNSMono`: más tinta a 700 que a 300, la negrita a 300 como la normal, pesos fuera de rango recortados al eje) |
| Peso de una fuente estática | R8, R9 | Tests con Menlo: con los defectos los píxeles son los de antes; con `font-weight-bold` 400 la negrita sale como la normal; `font-weight` 600 elige la cara bold | Pasa (tests con Menlo: con los defectos los píxeles son los de antes, bold a 400 sale como la normal, 600 elige bold y un empate va a la más pesada) |
| La celda no depende del peso | R10 | Test: la celda de Menlo y de SFNSMono es la misma con pesos 300 y 700 | Pasa (tests con Menlo y `SFNSMono`: `set_weights` no cambia la celda con pesos 300 y 700) |
| Respaldo | R11 | Test: una familia de respaldo variable dibuja con el peso pedido | Pasa (test con `SF NS Mono` como respaldo: toma los pesos al abrirse y al cambiarlos) |
| Qué se reconstruye al cambiar | R12 | Tests del renderer y de `Settings::diff`: un cambio de peso no reconstruye el atlas y uno de `line-height` sí; otra clave no cambia nada | Pasa (test del renderer con la GPU: un cambio de peso no reconstruye el atlas y dibuja las filas otra vez; `Settings::diff` separa `font_weight` y `font_metrics`; los de `line-height` reconstruyen, de la fase B) |
| Memoria | R13 | `footprint` con los defectos y con `line-height` 1.5 | Pasa en parte (medido por el usuario con `line-height` 1.5: 33 MB en la lectura baja y 77 MB en la alta, pico 124 MB; no se midió con los defectos, y no hay estructuras nuevas que crezcan) |
| Se ve en la ventana real | R5–R8 | Manual: cambiar `line-height`, `letter-spacing` y los pesos con la ventana abierta, y repetir `scripts/boxes.sh` con `line-height` 1.4 (pendiente de H5.4): sin costuras; `tmux`, `vim` o `htop` se redimensionan | Pasa (probado por el usuario: `scripts/boxes.sh` con `line-height` y `letter-spacing` cambiados, sin costuras; y los pesos con Fantasque, que solo tiene Regular y Bold: con `font-weight = regular` y `font-weight-bold = bold` la negrita se distingue del texto normal; `tmux`, `vim` y `htop` no se probaron) |
| Documentación | R14 | `configuracion.md`, `tipografia.md` y la lista de claves aplicadas | Pasa (`configuracion.md` y `tipografia.md` describen las cuatro claves y quitan el límite de la negrita de las variables) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en local y CI en verde) |

## Decisiones que necesito que apruebes
1. **Unidades.** `letter-spacing` y el exceso de `line-height` se calculan en la celda ya escalada: `letter-spacing` en puntos (se ve igual en pantallas 1× y 2×, igual que `font-size` y el margen) y no en píxeles físicos como decía `configuracion.md`. Lo actualizo. La alternativa era píxeles físicos, que se ven la mitad de grandes en una pantalla Retina.
2. **Reparto del interlineado.** La altura sobrante o faltante se reparte por igual arriba y abajo, y el subrayado y el cursor ocupan la celda entera como hoy. No hay claves para mover la línea base o el subrayado por separado (Ghostty tiene `adjust-*`; aquí no hace falta todavía).
3. **Rangos.** `line-height` de 0.5 a 3 y `letter-spacing` de −10 a 50 puntos. Fuera de ellos se avisa y se conserva el valor anterior, como `font-size`. Con menos de 1 la tinta que sobresale se recorta en el borde de la celda.
4. **Valores de peso.** Nombres de la escala CSS más enteros de 1 a 1000, y para una fuente estática se elige la cara más cercana (no solo regular y bold). La alternativa era aceptar solo `regular` y `bold`, que no cubre `light` ni `medium`.
5. **Sin negrita sintética.** Si la familia no tiene una cara más pesada y no es variable, la negrita se ve como el texto normal, como hoy. Engrosar el trazo con código queda fuera.
6. **Defectos de fuentes variables.** Una variable se dibuja con `wght` 400 (no con su peso por defecto) para que `font-weight = regular` signifique siempre lo mismo. Una variable que hoy usara otro peso por defecto cambiaría de aspecto al actualizar.
7. **Peso solo del eje `wght`.** No se tocan `wdth`, `slnt` ni `opsz`.
