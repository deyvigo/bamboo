# Spec H8.1 — Abrir pestañas

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h81-abrir-pestañas)

**Estado: Verificada**

## Alcance
Una barra de pestañas arriba de la ventana, dibujada por Bamboo, con una pestaña por sesión (shell + PTY + `Terminal`) y un botón `+`. La acción `new_tab` (por defecto `cmd+t`) y el botón abren una sesión nueva e independiente, que pasa a ser la activa. Un clic en una pestaña la activa (decisión 2). Cuando la shell de una pestaña termina, se cierra esa pestaña; con la última se cierra la ventana.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `close_tab` y la confirmación con un proceso en marcha | [H8.2](../../historias/incremento-08-pestanas.md#h82-cerrar-pestañas) |
| `next_tab`, `previous_tab`, `goto_tab:N` | [H8.3](../../historias/incremento-08-pestanas.md#h83-cambiar-de-pestaña) |
| Títulos con `tab-title-format` y OSC 0/2 | [H8.4](../../historias/incremento-08-pestanas.md#h84-títulos): aquí la etiqueta es el nombre de la shell (R9) |
| Renombrar y reordenar | [H8.5](../../historias/incremento-08-pestanas.md#h85-renombrar-y-reordenar) |
| Indicador de actividad | [H8.6](../../historias/incremento-08-pestanas.md#h86-actividad) |
| Scroll horizontal con muchas pestañas | [H8.7](../../historias/incremento-08-pestanas.md#h87-muchas-pestañas): aquí las que no caben no se dibujan (R3) |
| `tab-bar-height`, `tab-show-close-button` y colores de la barra | [H8.8](../../historias/incremento-08-pestanas.md#h88-estilo-de-la-barra): aquí la altura es fija (R4) |
| Abrir la pestaña nueva en el directorio de la activa | Con la integración de zsh (OSC 7, [incremento 10](../../historias/incremento-10-zsh.md)) |
| Pestañas nativas de macOS (`NSWindow` tabbing) | No se hace (decisión 1) |
| Hover y botón de cerrar en cada pestaña | H8.2 y H8.8 |

## Requisitos
**Acción y atajo (`bamboo-input`)**
- **R1** `Action::NewTab`, con el nombre `new_tab` y la descripción «Opens a new tab with its own shell». Sale de `LATER_ACTIONS` y entra en `ACTIONS` la primera, como el grupo «Pestañas» de [atajos.md](../../atajos.md#acciones-disponibles). No admite argumento ni es de `main_screen_only`. Atajo por defecto `cmd+t` (`ctrl+shift+t` en Linux, la sustitución de siempre). Se redefine, se desactiva y puede acabar una secuencia como cualquier otra acción.

**Disposición (`bamboo-ui`, sin winit ni wgpu)**
- **R2** `Tabs<T>`: la lista ordenada de pestañas y cuál es la activa. `push` añade al final y activa la nueva; `activate(i)`; `remove(i)` quita una y, si era la activa, activa la que queda a su derecha o, si no hay, la de su izquierda; nunca deja un índice activo fuera de la lista. Vacía solo tras quitar la última.
- **R3** `TabStrip::layout(count, columns)`: dónde va cada pestaña y el `+` en una barra de `columns` celdas. Todas las pestañas tienen el mismo ancho: el que cabe repartiendo las columnas (menos las 3 del `+`), entre un mínimo de 8 y un máximo de 24 celdas. Empiezan en la columna 0, una tras otra, y el `+` (3 celdas, ` + `) va justo después de la última que cabe. Con menos de 8 celdas por pestaña solo se colocan las que caben enteras; el resto no se dibuja ni recibe clics (H8.7 lo resuelve). `hit(col)` dice si una columna es una pestaña, el `+` o nada.

**Dibujo (`bamboo-render`)**
- **R4** **Barra arriba**, a todo el ancho de la ventana, de alto fijo `max(32 pt, alto de celda)` en píxeles físicos (32 pt es el defecto documentado de `tab-bar-height`). La rejilla empieza debajo, con su padding: la barra no tapa ninguna fila. Con `GridSettings::tab_bar_pt = 0` no hay barra (los tests del renderer siguen igual).
- **R5** `Renderer::set_tab_bar(labels, active)` da las etiquetas y la activa. Cada pestaña es ` etiqueta ` alineada a la izquierda y cortada con `…` si no cabe, en la cara normal de la fuente del terminal y moldeada de una vez (un carácter ancho ocupa dos celdas), centrada en vertical en la barra.
- **R6** **Colores** (sin configuración hasta H8.8): la pestaña activa tiene el fondo y el texto por defecto del terminal, con la misma opacidad que las celdas vacías, así que se funde con él. El resto de la barra, las inactivas y el `+` tienen un fondo que mezcla un 8 % del texto sobre el fondo, opaco salvo con `background-opacity` menor que 1, donde lleva esa opacidad. El texto de las inactivas mezcla un 60 % del texto sobre el fondo. Entre dos pestañas inactivas hay un separador `│` en el último hueco de la izquierda. No cambian con `DECSCNM` ni con la selección.
- **R7** La barra se reconstruye cuando cambian las etiquetas, la activa, el ancho de la ventana o lo que dibuja sus glifos (atlas vaciado, fuente, tamaño, métricas, colores, opacidad). Sin cambios no sube nada. Sus buffers son uno por capa (fondo y texto), del ancho de la ventana en celdas, y solo crecen si la ventana se ensancha.

**Sesiones (`bamboo-app`)**
- **R8** Cada pestaña es una **sesión independiente**: su shell, su PTY, su `Terminal` (historial, selección, modos) y su hilo lector. La salida de una pestaña en segundo plano se procesa en su `Terminal` y sus respuestas a consultas (DA, posición del cursor, colores) se envían a su shell, pero no pide fotograma. Las teclas, el ratón, el pegado y los atajos van a la activa.
- **R9** La etiqueta de una pestaña es el nombre de archivo de la shell (`zsh`) hasta H8.4.
- **R10** `new_tab` y un clic en el `+` abren una pestaña al final y la activan. Si la shell no arranca, se registra el error y la pestaña no se crea; la activa sigue igual.
- **R11** Un **clic en una pestaña** la activa. Los clics en la barra no llegan al programa ni empiezan una selección, y soltar el botón sobre ella tampoco.
- **R12** **Al activar** una pestaña: si el tamaño de la rejilla cambió mientras estaba en segundo plano, su `Terminal` y su PTY se ajustan entonces, una sola vez (reflow incluido). El renderer redibuja todas las filas con su `Terminal`, el cursor vuelve a mostrarse entero, la vista de las pestañas anteriores se queda como estaba, y con el foco en la ventana la que se deja recibe «foco perdido» y la nueva «foco ganado» si las pidieron (`?1004`). Una secuencia de atajos pendiente se cancela.
- **R13** Lo que cambia la configuración en caliente (tamaño de celda, colores por defecto, historial, estilo del cursor) llega a **todas** las pestañas, no solo a la activa.
- **R14** **Cuando una shell termina**, su pestaña se cierra (las demás siguen). Si era la activa, se activa la de su derecha o la de su izquierda (R2, R12). Al cerrar la última se cierra la ventana, como hoy ([H1.4](../H1.4-shell-exit/spec.md)).
- **R15** La ventana se abre con la misma rejilla de antes (24 × 80): su alto suma el de la barra. El tamaño mínimo también la suma. Las coordenadas del ratón sobre la rejilla descuentan la barra.

**Memoria y documentación**
- **R16** Las pestañas inactivas no tienen buffers de render ni instancias GPU: hay **un** renderer y lo usa la activa. Una pestaña nueva cuesta su `Terminal` vacío, su PTY y su hilo lector; se mide con `footprint` con 1 y con varias pestañas (presupuesto ≤ 2 MB por pestaña, [memoria.md](../../memoria.md)).
- **R17** Se actualizan `atajos.md` (`cmd+t`, la nota de los atajos que llegan con su incremento), `interfaz.md`, `arquitectura.md` (`bamboo-ui`), `memoria.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `new_tab` crea una sesión nueva e independiente | R1, R8 a R10, R12 | Tests de `bamboo-input`: `cmd+t` y `ctrl+shift+t`, el nombre se lee y se lista. Tests de `bamboo-config`: la línea ya no se ignora. Manual: `cmd+t` abre una pestaña con un prompt nuevo; `cd /tmp` en una no cambia la otra; un `yes` en segundo plano no impide escribir en la activa; `keybind = cmd+t=unbind` | Cumplido |
| El botón `+` hace lo mismo | R3, R10, R11 | Tests de `TabStrip`: anchos, mínimo y máximo, posición del `+`, `hit`. Manual: clic en `+`; clic en una pestaña la activa; los clics en la barra no seleccionan ni llegan a `vim` con `mouse=a` | Cumplido |
| La barra se ve encima del terminal y no le quita filas sin avisar | R4 a R7, R15 | Tests del renderer (dibujo fuera de pantalla): la barra arriba con la activa del color del terminal y las inactivas del de la barra; la rejilla empieza debajo; una etiqueta larga acaba en `…`; cambiar la activa o el ancho reconstruye la barra sin reconstruir filas; sin barra, todo como antes. Manual: la ventana abre con `tput lines` 24 y `tput cols` 80; con `background-opacity = 0.8` | Cumplido |
| Las pestañas no se mezclan | R2, R8, R12 a R14 | Tests de `Tabs`: `push`, `activate`, `remove` de la activa, de la última, de una inactiva. Manual: redimensionar con dos pestañas y volver a la otra (`tput cols` correcto); `cmd+plus` con dos pestañas; `exit` en una inactiva y en la activa; `exit` en la última cierra la ventana | Cumplido |
| Memoria | R16 | Manual: `footprint` con 1 y con 5 pestañas (con salida en cada una), apuntado en `memoria.md` | Cumplido |
| Documentación | R17 | `atajos.md`, `interfaz.md`, `arquitectura.md`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones (aprobadas)
1. **Barra propia, no pestañas nativas de macOS.** Las nativas son una ventana (y un renderer) por pestaña, lo que choca con «las pestañas inactivas no tienen buffers de render» y con las ventanas de la barra lateral (incremento 9), que agrupan pestañas dentro de una misma ventana.
2. **El clic en una pestaña entra en H8.1** (aprobado por el usuario): sin él, las pestañas abiertas no se podrían volver a ver hasta H8.3, y el hit-testing ya hace falta para el `+`.
3. **La barra se ve siempre**, también con una pestaña (aprobado por el usuario): el `+` está siempre a mano y la rejilla no cambia de tamaño al abrir la segunda.
4. **Se dibuja con el shader de la rejilla.** El fondo son quads del alto de la barra sin glifo y el texto son celdas normales desplazadas para quedar centradas; cada capa tiene su propio bloque de uniformes (origen y tamaño de quad). El único cambio del shader es no leer el atlas en el hueco en blanco, porque un quad más alto que la celda leería fuera de su hueco.
5. **Pestañas del mismo ancho**, que no dependen de la etiqueta: la disposición solo depende del número de pestañas y del ancho, el clic no cambia de sitio al cambiar un título (H8.4) y el renderer y la aplicación calculan lo mismo con `TabStrip`.
6. **Las pestañas en segundo plano se ajustan al tamaño al activarlas**, no en cada `Resized`: arrastrar el borde de la ventana con diez pestañas no hace diez reflows por evento. A cambio, un programa en segundo plano no ve el tamaño nuevo hasta que vuelves a su pestaña.
7. **La pestaña nueva va al final**, como en Terminal.app y los navegadores, y abre en el directorio de inicio de la shell.
8. **La rama sale de `main`** (`feat/open-tabs`).
