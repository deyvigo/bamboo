# Spec H7.7 — Pantalla completa

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h77-pantalla-completa)

**Estado: Verificada**

## Alcance
La acción `toggle_fullscreen` mete la ventana en pantalla completa o la saca. Tiene atajo por defecto (`cmd+ctrl+f` en macOS, `f11` en Linux) y, como cualquier otra acción, se redefine o se desactiva con `keybind =`. Hoy [H7.2](../H7.2-keybind-config/spec.md) acepta `toggle_fullscreen` en el `.conf` y la ignora; esta historia la crea.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Pantalla completa no nativa en macOS (sin animación ni escritorio propio, como `macos-non-native-fullscreen` de otros terminales) | No se hace (decisión 1) |
| Una clave para arrancar en pantalla completa o recordar el estado entre sesiones | No se hace |
| Un menú «Ver» con «Pantalla completa» | Con el menú propio de la aplicación ([H12.5](../../historias/incremento-12-release.md#h125-comportamiento-de-ventana-en-macos)) |
| Cambios de `background-opacity` o `background-blur` en pantalla completa | No se hace: la ventana se pinta igual |

## Requisitos
**Acción (`bamboo-input`)**
- **R1** `Action::ToggleFullscreen`, con el nombre `toggle_fullscreen` y la descripción «Enters or leaves full screen». Sale de `LATER_ACTIONS` y entra en `ACTIONS` en el lugar del grupo «Ventana» de [atajos.md](../../atajos.md#acciones-disponibles) (después de las de fuente y antes de `open_config`), así que aparece en `+list-actions` y `+list-keybinds` en ese orden. No admite argumento. No es de `main_screen_only`: vale también en la pantalla alternativa (`vim`, `less`).
- **R2** Atajo por defecto: `cmd+ctrl+f` en macOS y `f11` (sin modificadores) en Linux. Es un valor explícito de la fila de Linux, no la sustitución `cmd` → `ctrl+shift`.
- **R3** Se redefine, se desactiva (`unbind`), puede ser el final de una secuencia y una línea del usuario que la nombra ya no se ignora, como cualquier otra acción (H7.2, H7.3).

**Aplicación (`bamboo-app`)**
- **R4** La acción alterna con el estado real de la ventana (`Window::fullscreen()`): sin pantalla completa pide `Fullscreen::Borderless(None)` (el monitor donde está la ventana); con ella, `None`. En macOS winit usa la pantalla completa **nativa** (escritorio propio y animación del sistema), la misma del botón verde: el atajo saca de la pantalla completa a la que se entró con el botón, y al revés.
- **R5** El cambio de tamaño que produce entrar o salir es un `Resized` normal: la rejilla, el reflow ([H6.5](../H6.5-reflow/spec.md)) y el tamaño del PTY ([H1.3](../H1.3-terminal-size/spec.md)) se actualizan como al cambiar el tamaño de la ventana con el ratón. No hay código nuevo para eso.
- **R6** La tecla del atajo no llega al programa (como cualquier atajo), y la acción no mueve la vista ni borra la selección.
- **R9** **Sin texto estirado** (macOS). Mientras la ventana crece y el fotograma del nuevo tamaño aún no se ha pintado, el último fotograma se queda a su tamaño en la esquina superior izquierda (`contentsGravity` de la capa Metal), en vez de estirarse al tamaño nuevo. Lo que no cubre muestra el color de la ventana, que es el fondo del terminal. Vale para cualquier cambio de tamaño (también al arrastrar el borde). La animación propia del sistema al entrar en pantalla completa (su fundido) no se toca.

**Memoria y documentación**
- **R7** La tabla de por defecto sigue por debajo de 4 KiB (test de `heap_bytes`). Sin estructuras nuevas.
- **R8** Se actualizan `atajos.md` (la fila de la tabla, la nota de Linux, quitar `toggle_fullscreen` de las acciones que no existen), `memoria.md` y la nota de [H0.2](../H0.2-native-window/diseno.md#pantalla-completa).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `toggle_fullscreen` con `cmd+ctrl+f` en macOS (pantalla completa nativa) y `f11` en Linux | R1, R2, R4, R5 | Tests de `bamboo-input`: los atajos por defecto de las dos plataformas; el nombre se lee y se escribe; no es de `main_screen_only`. Manual (macOS): `cmd+ctrl+f` entra y sale con la animación del sistema; entrar con el botón verde y salir con el atajo; `tput cols` cambia al entrar y al salir; dentro de `vim` | Cumplido |
| Es redefinible como cualquier otro atajo | R3 | Tests de `bamboo-config`: la línea ya no se ignora, `unbind` y en una secuencia. Tests de `bamboo-input`: `with_directives`. Manual: `keybind = cmd+enter=toggle_fullscreen` y `keybind = cmd+ctrl+f=unbind` | Cumplido |
| Listados | R1 | Test de `bamboo-app`: `+list-actions` y `+list-keybinds --default` la incluyen | Cumplido ||
| Sin texto estirado | R9 | Manual (macOS): al entrar y salir con `cmd+ctrl+f` la letra no se agranda; al arrastrar el borde de la ventana tampoco. Sin aviso «frame gravity» en el log | Cumplido |
| Memoria | R7 | Test de `heap_bytes` de los defaults | Cumplido ||
| Documentación | R8 | `atajos.md`, `memoria.md`, diseño de H0.2 | Cumplido ||
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

`f11` en Linux se verifica solo con tests: no hay una máquina Linux con ventana para la comprobación manual.

## Decisiones (aprobadas)
1. **Pantalla completa nativa en macOS** (R4), la del botón verde, con su escritorio propio y su animación. Es lo que pide el CA y lo que espera un usuario de macOS. La alternativa (pantalla completa simple, instantánea y sin escritorio propio) queda fuera; si alguien la pide, sería una clave aparte.
2. **`f11` sin modificadores en Linux** (R2), la convención de GNOME Terminal y Konsole, no `ctrl+shift+f`. A cambio, `f11` deja de llegar a los programas en Linux salvo que se haga `keybind = f11=unbind`.
3. **El estado se lee de la ventana** (R4), no se guarda en Bamboo: así el atajo y el botón verde (o el gesto del sistema) nunca se desincronizan.
4. **Vale en la pantalla alternativa** (R1): pasar a pantalla completa dentro de `vim` es útil, y `cmd+ctrl+f` no es una tecla que use un programa de terminal.
5. **La rama sale de `main`** (`feat/fullscreen`). H7.6 se deja para después.

## Corrección posterior (rama `fix/fullscreen-resize`)
Al entrar en pantalla completa, a veces se veía un momento el frame del tamaño anterior, pequeño en la esquina, y luego saltaba al tamaño nuevo. Con trazas se vieron tres causas, corregidas así:
1. **Un frame con el tamaño viejo**: al entrar, la ventana ya tiene el tamaño nuevo antes de que llegue su evento, y se presentaba un frame con la superficie vieja. Ahora, si al dibujar la ventana es más grande que la superficie, se aplica el tamaño antes de dibujar. Solo cuando crece: al salir, un frame pequeño antes de la animación del sistema se veía como un corte, y el grande es el que el sistema anima.
2. **Un bucle de redibujo con `cursor-blink-style = expand`**: durante la transición de 150 ms el nivel del cursor cambia en cada vuelta del bucle y cada cambio pedía un frame; el ritmo de la pantalla los aplazaba y se volvían a pedir al momento (unas 49 000 peticiones en unos segundos), ocupando el hilo principal durante la animación. Ahora solo se pide un frame cuando cambia el paso del cursor que se dibuja (16 pasos).
3. **Pulsaciones rápidas de `cmd+ctrl+f`**: winit guarda la petición que llega durante la animación y la aplica después, encadenando entradas y salidas con tamaños a medias. Ahora `toggle_fullscreen` se ignora hasta que la ventana vuelve a verse tras la animación (o 1 s como mucho), como el botón verde, que el sistema desactiva mientras tanto.

Verificado con tests (crecer o no, el plazo entre cambios, el paso del cursor) y manualmente por el usuario.
