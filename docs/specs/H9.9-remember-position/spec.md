# Spec H9.9 — Recordar la posición

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h99-recordar-la-posición)

**Estado: Verificada**

## Alcance
Desde H9.6, Bamboo guarda al cerrar el tamaño de la ventana y la barra lateral, pero no dónde está la ventana: al abrir, macOS la coloca a su manera. Esta historia guarda también la **posición** y abre la ventana en ella, salvo que ya no caiga en ninguna pantalla.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Reabrir a pantalla completa, o en el mismo escritorio (Space) de macOS | No se pide |
| Una clave para no recordar la posición | [H12](../../historias/incremento-12-release.md) (`window-save-state`), como el tamaño (H9.6 decisión 4) |
| Varias ventanas del sistema | No las hay: Bamboo tiene una ventana |

## Requisitos

**Archivo de estado (`state.rs`)**
- **R1** El estado de H9.6 gana `window-x` y `window-y`: la esquina superior izquierda del marco de la ventana (con la barra de título), en points, en las coordenadas del escritorio que da el sistema (origen arriba a la izquierda de la pantalla principal). Pueden ser negativas (una pantalla a la izquierda o encima de la principal). Un valor no finito o de más de 100 000 en valor absoluto se ignora; si falta uno de los dos, no hay posición.

**Guardar**
- **R2** Al terminar la aplicación (los caminos de H9.6 R4), se guarda la posición junto al tamaño. A pantalla completa se conserva la que había en el archivo, como el tamaño (H9.6 R5).

**Restaurar**
- **R3** Al arrancar, si hay una posición guardada y es **visible**, la ventana se crea ya en ella y con el tamaño guardado, así que no se ve saltar de sitio. Visible quiere decir que la franja de arriba de la ventana (su ancho guardado y el alto de la barra de pestañas, 36 pt) se solapa con alguna de las pantallas conectadas en al menos 40 × 20 pt: queda algo de donde agarrarla y arrastrarla (decisión 2).
- **R4** Si no es visible (la pantalla se desconectó, cambió la disposición o la resolución) o no hay posición guardada, la ventana se abre donde la pone macOS, como hoy. El tamaño se restaura igual (H9.6 R7).
- **R5** (Cambiado durante la implementación, decisión 6:) Al mostrar una ventana nueva, macOS la mete entera en la pantalla, así que una ventana que se cerró pasando un poco un borde volvía pegada a él. Tras crearla y darle su tamaño, Bamboo la vuelve a poner en la posición guardada, una sola vez al arrancar. Lo que macOS haga después con ella se respeta.

**Documentación**
- **R6** Se actualizan `interfaz.md`, `configuracion.md` (qué guarda el archivo de estado), `memoria.md`, la tabla de specs y la fila de «Fuera de alcance» de H9.6.

**Memoria**
- **R7** Dos `f32` más en el estado guardado; leer las pantallas es una consulta al sistema al arrancar.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Archivo de estado | R1 | Tests de `state.rs`: ida y vuelta con la posición, valores negativos, fuera de rango, uno solo de los dos | Pasa (tests de `state.rs`) |
| Se guarda la posición y al abrir vuelve a ella | R2, R3 | Tests de la decisión de visibilidad (sin winit): dentro de una pantalla, en una segunda pantalla a la izquierda (x negativa), medio fuera por un borde con la franja aún visible, solo un trozo menor de 40 × 20 pt, fuera de todas, sin pantallas. Manual: mover la ventana, cerrar y abrir (también con `cmd+q`, cerrando la última pestaña y la última ventana): abre en el mismo sitio sin saltar; cerrar a pantalla completa conserva la posición de antes | Pasa (tests de `placement.rs`; manual del usuario en Bamboo, también con la ventana pasando un poco un borde) |
| Si la posición no está en ninguna pantalla, la pone macOS | R4, R5 | Tests anteriores. Manual: cerrar con la ventana en un monitor externo, desconectarlo y abrir: se abre en la pantalla del portátil; o editar `state.conf` con `window-x = 50000` | Pasa (tests de `placement.rs`; manual del usuario en Bamboo, también con la ventana pasando un poco un borde) |
| Documentación | R6 | `interfaz.md`, `configuracion.md`, `memoria.md`, tabla de specs, H9.6 | Hecho |
| Memoria | R7 | `memoria.md` | Hecho: nada crece con el uso; sin `footprint` |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones (aprobadas por el usuario)
1. **Se guarda la esquina del marco, en points.** En points, porque con pantallas de distinta escala (Retina y externa) los píxeles no se corresponden entre pantallas; del marco y no del área de contenido, porque es lo que macOS usa para colocar ventanas.
2. **«Visible» es que la franja de arriba se solape al menos 40 × 20 pt con alguna pantalla.** Así una ventana medio fuera por un borde (como la dejó el usuario) se respeta, y una que quedó en una pantalla que ya no está no se abre perdida. Alternativa: exigir que la ventana entera esté dentro, que movería ventanas colocadas a propósito sobre un borde.
3. **A pantalla completa se conserva la posición del archivo**, como el tamaño (H9.6 R5). Si se movió la ventana en esta sesión y se cerró a pantalla completa, se abre donde estaba al empezar la sesión. Alternativa: seguir la posición en cada movimiento para guardar la última fuera de pantalla completa, que añade un evento más que atender.
4. **Sin clave para desactivarlo** hasta `window-save-state` (H12), como el tamaño.
5. **La historia es H9.9**, en el incremento 9 junto a H9.6, y la rama sale de `main` (`feat/remember-position`).
6. **(Durante la implementación) La posición se aplica otra vez tras crear la ventana** (R5): el usuario vio que una ventana cerrada pasando un poco un borde se abría pegada a él, porque macOS ajusta las ventanas nuevas a la pantalla; mover una ventana ya visible no lo hace.
