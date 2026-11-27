# Spec H10.4 — Actividad en la barra lateral

Historia: [incremento-10-zsh.md](../../historias/incremento-10-zsh.md#h104-actividad-en-la-barra-lateral)

**Estado: Verificada**

## Alcance
Redefinida por el usuario: la historia pedía mostrar en cada entrada de la barra lateral el directorio, el comando en ejecución y un icono de error. En su lugar, **cada entrada lleva la misma marca de actividad que las pestañas** (H8.6). Es una línea vertical del color de `tab-activity-color`, a la derecha de la entrada, encima de la línea que separa la barra lateral del terminal. La entrada sigue mostrando solo su icono y su título, como ahora.

Una ventana que no se está mostrando se marca cuando una de sus pestañas escribe algo, también el prompt al terminar un comando. La marca se quita al abrir la ventana.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Directorio, comando en ejecución y código de salida en la entrada | No se hace (decisión del usuario) |
| `OSC 133` y sus hooks | H10.5, que los usa para saltar entre prompts |
| Marcas distintas para salida y fin de comando, o para un error | No se hace, como en H8.6 |
| Una clave propia para el color o el grosor | No se hace: se usan los de las pestañas (decisión 3) |

## Requisitos

**Qué se marca (`bamboo-app`)**
- **R1** Cuando una pestaña de una ventana que no se muestra escribe algo, se marca la pestaña (su línea, que se verá al abrir la ventana). Se aplica la misma regla que H8.6 R3: no cuenta lo que escribe en los 300 ms siguientes a dejar de mostrarse.
- **R2** Una ventana que no se muestra lleva la marca si alguna de sus pestañas la lleva. La ventana que se muestra nunca la lleva.
- **R3** Al abrir una ventana, su pestaña activa pierde la marca, como al activar una pestaña (H8.6 R4). Las demás pestañas de esa ventana la conservan, y la barra de pestañas muestra cuáles escribieron. Al volver a dejar la ventana, solo vuelve a marcarse si alguna pestaña sigue marcada o si escribe algo después.
- **R4** Cerrar, abrir, mover o renombrar una ventana no cambia la marca de las demás.

**Dibujo (`bamboo-render`)**
- **R5** `SidebarEntry` dice si la entrada lleva la marca. Una entrada marcada se dibuja con una línea vertical del ancho de la de las pestañas (2 pt, redondeada a píxeles, al menos 1). Va pegada al borde derecho de la barra lateral, encima de la línea de división, y ocupa todo el alto de la tarjeta de la entrada, cortada a lo que se ve de ella (pilas al desplazar, H9.1). Es opaca aunque la ventana sea translúcida.
- **R6** Su color es el de `tab-activity-color`, que ya se recarga en caliente. La línea se dibuja igual con la barra replegada (H9.2) y al asomarla (H9.7). Sin marcas no se dibuja nada nuevo.

**Documentación**
- **R7** Se actualizan la historia (redefinida), `interfaz.md`, `configuracion.md` (`tab-activity-color` también marca ventanas), `memoria.md` y la tabla de specs.

**Memoria**
- **R8** Un `bool` por entrada de la barra lateral. La marca de la ventana se deduce de las de sus pestañas, sin estado propio.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Se marca la ventana con actividad | R1–R4 | Tests de la regla (sin winit): la ventana que se muestra no se marca, una pestaña de otra ventana sí, la gracia de 300 ms, y al abrir la ventana se quita la marca de su pestaña activa pero no la de las otras. Manual: `sleep 3; echo listo` en una ventana, abrir otra y a los 3 s aparece la línea; `sleep 3` sin salida también (el prompt); al abrir la ventana desaparece; en otra pestaña de esa ventana queda la línea de la pestaña | Pasa (tests de `activity.rs`: `window_marked` y la gracia de H8.6; manual del usuario: salida, `sleep` sin salida, quitar al abrir, pestaña no activa que conserva su línea) |
| Dibujo | R5, R6 | Tests de `sidebar_shapes`: la posición y el alto de la línea, su color, una entrada en una pila cortada, nada sin marcas. Manual: con la barra desplegada, replegada y asomada; `tab-activity-color = #ff0000` al guardar | Pasa (tests `a_marked_entry_has_a_line_over_the_edge_as_tall_as_its_card`, `the_line_of_an_entry_in_a_stack_is_cut_to_what_shows`; manual del usuario: desplegada, replegada, asomada y `tab-activity-color` al guardar) |
| Documentación | R7 | Historia, `interfaz.md`, `configuracion.md`, `memoria.md`, tabla de specs | Hecho |
| Memoria | R8 | `memoria.md` | Hecho: un `bool` por entrada; sin `footprint` |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **Las pestañas de una ventana oculta también se marcan** (R1, R3). Hoy no se marcan, y al abrir la ventana no se sabría cuál escribió. La marca de la ventana se deduce de ellas, así que no hay dos estados que mantener de acuerdo.
2. **La línea ocupa todo el alto de la tarjeta** de la entrada, sobre la división y no dentro de la tarjeta, como pediste. A diferencia de la de las pestañas, no se recorta por las esquinas redondeadas, porque la división es recta.
3. **Mismo color y grosor que las pestañas** (`tab-activity-color`, 2 pt), sin claves nuevas.
4. **El identificador sigue siendo H10.4**, con la historia reescrita y el CA original anotado como descartado. H10.5 y H10.6 no cambian.
5. **La rama sale de `main`** (`feat/window-activity`).
