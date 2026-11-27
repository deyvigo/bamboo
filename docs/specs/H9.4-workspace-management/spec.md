# Spec H9.4 — Gestión de ventanas

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h94-gestión-de-ventanas)

**Estado: En curso**

## Alcance
Las ventanas de la barra lateral se **renombran** en la propia entrada (doble clic sobre ella, como las pestañas de [H8.5](../H8.5-rename-reorder-tabs/spec.md)), se **reordenan** arrastrándolas por la barra y se **cierran** con `close_workspace` (`cmd+shift+w`), preguntando solo si en alguna de sus pestañas corre un programa. Un clic derecho en la barra lateral abre un **menú contextual nativo** de macOS con esas acciones y `New Space`. Crear ventanas (`new_workspace`, el botón `New Space`) ya llegó con [H9.1](../H9.1-window-list/spec.md).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Atajo por defecto para `rename_workspace` | No se hace, como decidió el usuario: la acción existe y se puede asignar en el `.conf` |
| Menú contextual en Linux | No se hace: allí quedan el doble clic, el arrastre y los atajos |
| Menú contextual en las pestañas | No se hace: la historia lo pide para las ventanas |
| Arrastrar una pestaña a otra ventana | No se hace |
| Guardar los nombres y el orden al cerrar Bamboo | [H12](../../historias/incremento-12-release.md) (`window-save-state`) |
| `next_workspace`, `previous_workspace`, `goto_workspace:N` | [H9.5](../../historias/incremento-09-barra-lateral.md#h95-navegación-con-teclado) |
| Barra a la derecha | [H9.3](../../historias/incremento-09-barra-lateral.md#h93-lado-configurable) |

## Requisitos
**Acciones (`bamboo-input`)**
- **R1** `Action::CloseWorkspace` (`close_workspace`, «Closes the active space and its tabs»), con `cmd+shift+w` por defecto en macOS y `ctrl+alt+shift+w` en Linux (`ctrl+shift+w` ya es `close_tab` allí).
- **R2** `Action::RenameWorkspace` (`rename_workspace`, «Edits the name of the active space in the sidebar»), **sin atajo por defecto**. Las dos salen de `LATER_ACTIONS` y van después de `new_workspace` en los listados. Ninguna es de `main_screen_only`.

**Renombrar (`bamboo-app`, `bamboo-render`)**
- **R3** **Empezar**: un doble clic en una entrada (dos pulsaciones del botón izquierdo sobre la misma en menos de `MULTI_CLICK`, 400 ms), `Rename Space` en el menú o `rename_workspace` (la activa) abren la edición del nombre en esa entrada. Si la barra es tan estrecha que el texto no cabe (menos de tres celdas, como en [H9.2](../H9.2-sidebar-collapse/spec.md) R4), antes se despliega. Si ya se edita un nombre, de pestaña o de ventana, no pasa nada.
- **R4** **Editar**: el campo es el `LineEdit` de H8.5, con sus teclas, el IME y `cmd+v`, y se dibuja donde va la carpeta, como el de las pestañas (todo seleccionado al abrir; si no cabe, se desplaza para que el cursor se vea). Mientras dura, las teclas van al campo. `enter` guarda, `escape` cancela y un clic fuera del campo guarda y luego hace lo suyo. Si la ventana se cierra mientras se edita, la edición se pierde.
- **R5** **Nombre**: guardar un texto con algo más que blancos lo pone como nombre de la ventana, que se ve en lugar de la carpeta y no cambia con `cd`; la letra del icono es la primera del nombre. Guardar un texto vacío quita el nombre y vuelve la carpeta.

**Reordenar (`bamboo-app`)**
- **R6** Pulsar una entrada la activa (como hoy); mientras el botón sigue pulsado, al pasar el puntero sobre otra entrada la arrastrada ocupa su lugar y las de en medio se corren, como las pestañas en H8.5. La ventana activa sigue siendo la misma. Cuando cambia el orden (al arrastrar o al cerrar una ventana), las entradas se deslizan en 180 ms desde donde estaban hasta su sitio nuevo, con la curva de las pestañas.
- **R6b** Arrastrar una pestaña por la barra vuelve a reordenarla: desde H9.1 la barra está donde estaba la de título y macOS movía la ventana en su lugar. La ventana ya no se mueve sola desde esa zona; solo `drag_window` la mueve, desde los huecos vacíos de arriba.

**Cerrar (`bamboo-app`)**
- **R7** `close_workspace` cierra la ventana activa, y `Close Space` del menú la de la entrada. Si en alguna de sus pestañas corre en primer plano un programa distinto de la shell, antes pregunta con un diálogo del sistema («Close this space?», con el nombre del programa, y «and N more» si son varios); si no, cierra al momento. Cerrar termina las shells de todas sus pestañas (`SIGHUP`), como cerrar una pestaña.
- **R8** Al cerrar la ventana activa se muestra la siguiente (o la anterior si era la última), como en H9.1 R4; cerrar otra no cambia la activa. Al cerrar la última ventana la aplicación termina.

**Menú contextual (`bamboo-app`, macOS)**
- **R9** Un clic derecho en una entrada abre bajo el puntero un `NSMenu` con `Rename Space`, `Close Space`, un separador y `New Space`; en cualquier otro sitio de la barra lateral, solo `New Space`. Mientras el menú está abierto, la entrada muestra el borde del hover. El clic derecho no activa la ventana; elegir una opción hace lo mismo que su acción sobre esa entrada, y cerrarlo sin elegir no hace nada.

**Documentación**
- **R10** Se actualizan `interfaz.md`, `atajos.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Atajos `rename_workspace` y `close_workspace` | R1, R2 | Tests de `bamboo-input`: atajos por defecto en macOS y Linux, nombres, listados, ya no son acciones de un incremento posterior | Hecho |
| Renombrar | R3 a R5 | Tests del dibujo del campo en una entrada (cursor, selección, letra del icono del nombre). Manual: doble clic en una entrada que no es la activa; escribir con acentos; `escape`; clic en el terminal guarda; nombre vacío vuelve a la carpeta; replegada, se despliega | Tests en verde (también el sitio para el texto, de GPU); manual pendiente |
| Reordenar arrastrando | R6, R6b | Tests de `Tabs::move_tab` (ya existen; la lista de ventanas es un `Tabs`) y del deslizamiento de las entradas. En la app con eventos sintéticos: al arrastrar una pestaña llegan las posiciones del puntero y la ventana no se mueve; arrastrar desde un hueco de la barra lateral sí la mueve. Manual: arrastrar la primera al final y la última al principio; la activa sigue siendo la misma | Manual pendiente |
| Cerrar | R7, R8 | Tests del texto del diálogo (uno, varios, sin nombre). Manual: `cmd+shift+w` con la shell en el prompt cierra sin preguntar; con `vim` en una pestaña pregunta y `Cancel` no cierra; cerrar la última ventana termina Bamboo | Tests en verde; manual pendiente |
| Menú contextual | R9 | Manual: clic derecho en una entrada y en un hueco; cada opción; `escape` cierra el menú sin hacer nada | Tests de las opciones y de sus `tag`; manual pendiente |
| Documentación | R10 | `interfaz.md`, `atajos.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | En local en verde; CI pendiente |

## Decisiones
1. **Menú nativo** (`NSMenu`), como eligió el usuario: aspecto, teclado y accesibilidad del sistema, con poco código, igual que los diálogos de `NSAlert`.
2. **Preguntar solo si corre un programa**, como eligió el usuario: es la regla de `cmd+w` (H8.2) aplicada a todas las pestañas de la ventana.
3. **Renombrar con doble clic y sin atajo por defecto**, como pidió el usuario: igual que las pestañas con el ratón; `rename_workspace` queda para el `.conf`.
4. **`ctrl+alt+shift+w` en Linux**: `cmd+shift+w` se convertiría en `ctrl+shift+w`, que ya es cerrar pestaña.
5. **Un solo campo de edición a la vez**: el de las pestañas y el de las ventanas comparten `Renaming`, que dice a quién pertenece.
6. **Ventana no movible por el sistema** (R6b): macOS decide mover la ventana antes de que la pulsación llegue a la aplicación, así que no basta con desactivarlo al pulsar una pestaña; se desactiva siempre y se activa solo para `drag_window`, hasta el siguiente movimiento del puntero.
7. **La rama sale de `main`** (`feat/workspace-management`).
