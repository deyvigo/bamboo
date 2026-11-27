# Spec H8.7 — Muchas pestañas

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h87-muchas-pestañas)

**Estado: Verificada**

> [H8.8](../H8.8-tab-bar-style/spec.md) sustituye las flechas y el desplazamiento de pestaña en pestaña (R2 a R6, decisiones 1 y 3) por un desplazamiento suave en píxeles con las pestañas apiladas en los bordes.

## Alcance
Con muchas pestañas, estas se comprimen hasta un ancho mínimo configurable (`tab-min-width`); a partir de ahí la barra muestra las que caben y se desplaza en horizontal, con flechas a los lados o con la rueda y el trackpad. Así ya no hay pestañas abiertas que no se ven ([H8.1](../H8.1-open-tabs/spec.md), [H8.3](../H8.3-switch-tabs/spec.md)).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Desplazar la barra al arrastrar una pestaña hasta un borde | No se hace: se arrastra entre las que se ven |
| Una lista desplegable de todas las pestañas | No se hace |
| Desplazamiento suave por píxeles | No se hace: se desplaza de pestaña en pestaña |
| Ancho máximo configurable | [H8.9](../../historias/incremento-08-pestanas.md#h89-configurar-la-barra) |
| El aspecto de las flechas y del `+` (glifos, colores, tamaño) | [H8.8](../H8.8-tab-bar-style/spec.md): aquí son texto como el resto de la barra |

## Requisitos
**Configuración (`bamboo-config`)**
- **R1** `tab-min-width`: entero de 4 a 24 celdas (defecto 12, recarga en caliente). Es lo más estrecha que se hace una pestaña antes de desplazar la barra.

**Disposición (`bamboo-ui`)**
- **R2** `TabStrip::layout(count, columns, StripOptions { min_width, offset })`. Si caben todas con al menos `min_width` celdas, todo es como hoy (anchos iguales entre el mínimo y 24, el `+` detrás). Si no, la barra **desborda**: ` ‹ ` (3 celdas) a la izquierda, las pestañas que caben, ` › ` y el `+` detrás; las que se ven reparten el espacio con anchos iguales de al menos `min_width`. `offset` es la primera pestaña que se ve, limitado para que la última vista sea la última pestaña. `TabStrip` dice cuál es la primera que se ve (`first`), si se puede desplazar a cada lado, y `hit` da también `Hit::ScrollLeft` y `Hit::ScrollRight`.
- **R3** `TabStrip::offset_showing(index)`: el desplazamiento más cercano al actual con el que se ve la pestaña `index`.

**Barra (`bamboo-render`)**
- **R4** `set_tab_strip(StripOptions)`; la barra dibuja la disposición de R2. Las flechas van en el color del texto cuando se puede desplazar hacia su lado y atenuadas cuando no. La línea de actividad ([H8.6](../H8.6-tab-activity/spec.md)) y el campo de renombrar ([H8.5](../H8.5-rename-reorder-tabs/spec.md)) siguen a sus pestañas.

**Aplicación (`bamboo-app`)**
- **R5** **Flechas**: un clic en ` ‹ ` o ` › ` desplaza una pestaña hacia ese lado.
- **R6** **Rueda y trackpad** sobre la barra desplazan las pestañas, no el terminal: una pestaña por paso de la rueda, y con el trackpad una por cada ancho de pestaña recorrido (el gesto horizontal o el vertical, el que domine). Sin desborde no hace nada.
- **R7** **La activa a la vista**: al activar una pestaña (clic, atajos, abrir, cerrar) la barra se desplaza lo justo para que se vea; al cambiar el tamaño de la ventana, el número de pestañas o `tab-min-width`, el desplazamiento se limita. Desplazar con las flechas o la rueda no cambia la activa, que puede quedar fuera de la vista.

**Documentación**
- **R8** Se actualizan `configuracion.md`, `interfaz.md`, `docs/ejemplos/bamboo.conf`, `memoria.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Ancho mínimo configurable | R1, R2 | Tests de `bamboo-config` (defecto, rango, `+show-config`, plantilla). Tests de `TabStrip` (sin desborde como hoy; desborde con flechas y anchos; `offset` limitado; `hit` de flechas, pestañas desplazadas y `+`; barra estrecha). Manual: `tab-min-width = 20` al guardar | Cumplido |
| Flechas o scroll para el resto | R3 a R7 | Tests de `offset_showing`. Tests de la barra (flechas atenuadas en los extremos, título y línea de actividad de una pestaña desplazada). Manual: 30 pestañas; flechas; rueda y trackpad sobre la barra; `cmd+9` y `cmd+1` muestran la última y la primera; `cmd+t` muestra la nueva; reducir la ventana | Cumplido |
| Documentación | R8 | `configuracion.md`, `interfaz.md`, `bamboo.conf`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **Desplazar de pestaña en pestaña**: todas miden lo mismo, así que no hay pestañas cortadas en los bordes y el clic y el dibujo salen de la misma disposición sin estado de píxeles.
2. **Defecto 12 celdas**, más que las 8 de hoy: con desplazamiento ya no hace falta encoger tanto, y 12 celdas dejan leer unos 9 caracteres del título.
3. **El `+` siempre se ve**, a la derecha de la flecha, para abrir una pestaña sin desplazar.
4. **Desplazar no activa**: como en los navegadores, mirar las pestañas no cambia la que se usa.
5. **La rama sale de `main`** (`feat/many-tabs`).
