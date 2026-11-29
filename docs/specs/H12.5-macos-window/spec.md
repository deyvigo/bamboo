# Spec H12.5 — Comportamiento de ventana en macOS

Historia: [incremento-12-release.md](../../historias/incremento-12-release.md#h125-comportamiento-de-ventana-en-macos)

**Estado: Verificada** (R6 comprobado en [H12.3](../H12.3-app-bundle/spec.md))

## Alcance
Hoy cerrar la ventana termina Bamboo (decisión de [H0.2](../H0.2-native-window/diseno.md)): la X roja, cerrar la última pestaña o que termine la shell de la última. Como en el resto de apps de macOS, cerrar la ventana la quita y Bamboo sigue en el Dock, sin ventana y soltando su memoria gráfica; un clic en el Dock abre una ventana nueva; `cmd+q` termina. Una clave nueva, `quit-after-last-window-closed`, deja el comportamiento de hoy a quien lo prefiera.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Varias ventanas a la vez (`cmd+n`) | Bamboo tiene una ventana con espacios en la barra lateral (H9) |
| Un menú del Dock propio (clic derecho → «New Window») | No se pide |
| Preguntar antes de `cmd+q` con programas en marcha | No se pide; hoy no pregunta |
| Mantener las shells vivas con la ventana cerrada | Decisión 1 |

## Requisitos

**Cerrar la ventana (`bamboo-app`)**
- **R1** La X roja, cerrar la última pestaña del último espacio (`cmd+w`) y que termine la shell de la última pestaña cierran la ventana, no Bamboo. Bamboo sigue con su icono en el Dock y su menú.
- **R2** Cerrar la ventana termina todas sus shells, como cerrar todos sus espacios (decisión 1). Con la X roja, si en alguna pestaña corre un programa (no la shell en su prompt), se pregunta antes con el diálogo de cerrar un espacio; cancelar deja la ventana como estaba.
- **R3** Al cerrar la ventana se guardan su tamaño, su sitio y la barra lateral (H9.6, H9.9). Los espacios y las pestañas no se guardan para restaurarlos (decisión 1): lo guardado por `window-save-state` se borra, como al cerrar la última pestaña (H11.3 R4).
- **R4** Sin ventana se suelta todo lo suyo: la ventana, la superficie, el dispositivo de la GPU, las fuentes y los terminales (decisión 3). Se mide el `footprint` sin ventana.

**Volver a abrir**
- **R5** Un clic en el icono del Dock sin ventana abre una nueva, como al arrancar: con el tamaño y el sitio guardados, y con lo que diga `window-save-state` (que, tras cerrar la ventana, no tiene nada). La configuración se vuelve a leer del disco.
- **R6** Abrir Bamboo otra vez desde Spotlight, Finder o `open` mientras corre es el mismo evento de macOS («reopen») y hace lo mismo que el clic en el Dock (decisión 4).
- **R7** Con la ventana abierta, el clic en el Dock (o abrir de nuevo) la trae al frente y la saca del Dock si estaba minimizada. No se abre una segunda.

**Terminar**
- **R8** `cmd+q` (y el menú de la app) termina Bamboo, con ventana o sin ella. Con ventana, guarda como hoy (H9.6, H11.3); sin ella no hay nada que guardar.
- **R9** `quit-after-last-window-closed = true` vuelve al comportamiento de hoy: cerrar la ventana termina Bamboo. Por defecto `false`. Se lee al cerrar la ventana, así que un cambio vale sin reiniciar.

**Documentación**
- **R10** `configuracion.md` (la clave), `interfaz.md` (ventana y Dock), `memoria.md` (el `footprint` sin ventana), la historia y la tabla de specs; la nota de H0.2 se marca como superada.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La X roja cierra la ventana y Bamboo sigue en el Dock; `cmd+q` termina | R1–R3, R8 | Tests de la decisión (cerrar o terminar según la clave; preguntar solo con programas en marcha). Manual: X roja, `cmd+w` en la última pestaña, `exit` en la última shell; Bamboo sigue en el Dock; `cmd+q` sin ventana termina; con un programa en marcha la X pregunta | Pasa: test de `after_close`; manual con X roja, `cmd+w`, `exit`, `cmd+q` y la pregunta con un programa en marcha |
| Clic en el Dock sin ventanas crea una nueva | R5–R7 | Manual: clic en el Dock, `open -a` / Spotlight sobre el `target/release/bamboo` en marcha, y con la ventana minimizada | Pasa: clic en el Dock sin ventana y con ella (también minimizada). Spotlight y `open -a` (R6), comprobados con el `.app` en [H12.3](../H12.3-app-bundle/spec.md): pasan. No se podían probar con el binario suelto: se comprueban en [H12.3](../../historias/incremento-12-release.md#h123-instalación) con el `.app` |
| Sin ventanas se liberan superficie y GPU | R4 | `scripts/script-fp.sh` con ventana y sin ella; registrado en `memoria.md` | Pasa: 73/31 MB con ventana (con/sin foco), 19 MB sin ella; memoria gráfica 448 KB, `IOSurface` 0 |
| Opción `quit-after-last-window-closed` | R9 | Test de `bamboo-config` (defecto, valores, plantilla). Manual: con `true`, la X termina | Pasa: test de la clave; manual con `true` |
| Documentación | R10 | `configuracion.md`, `interfaz.md`, `memoria.md`, historia, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Cerrar la ventana es cerrar todo lo que tiene**, como en Terminal.app y Ghostty: sus shells terminan y no vuelven al abrir otra, aunque `window-save-state = always` (eso restaura al **reabrir Bamboo** tras `cmd+q`). Alternativa: esconder la ventana con sus shells vivas; descartada porque no suelta memoria (R4) y una shell oculta sigue corriendo sin que se vea.
2. **La X roja pregunta si hay programas en marcha**, con el diálogo de cerrar un espacio (H9.4), porque ahora cerrar la ventana es como cerrar todos los espacios. Hoy no preguntaba porque cerraba Bamboo entero, igual que `cmd+q`, que sigue sin preguntar.
3. **Sin ventana se suelta la `Gui` entera** (ventana, renderer, GPU, fuentes, sesiones) y se crea de nuevo al reabrir, como al arrancar: es lo que más memoria devuelve y reutiliza el camino de arranque. Abrir cuesta lo que arrancar (unos cientos de ms).
4. **El clic en el Dock se recibe con un manejador del evento «reopen» de macOS** (`NSAppleEventManager`, `kAEReopenApplication`): winit no lo ofrece y su delegado de la aplicación es suyo. Es el mismo evento que manda macOS al abrir otra vez una app en marcha desde Spotlight o Finder, así que eso también abre la ventana. Se hace con `objc2`, como el menú contextual (H9.4).
5. **`quit-after-last-window-closed`**, con el nombre de Ghostty y por defecto `false`.
6. **La rama sale de `main`** (`feat/macos-window`).
