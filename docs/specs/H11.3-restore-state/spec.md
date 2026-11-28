# Spec H11.3 — Restaurar estado

Historia: [incremento-11-comodidades.md](../../historias/incremento-11-comodidades.md#h113-restaurar-estado)

**Estado: Verificada**

## Alcance
Hoy Bamboo recuerda el tamaño y el sitio de la ventana y el ancho de la barra lateral (H9.6, H9.9), pero al reabrirlo empieza siempre con un espacio y una pestaña. Esta historia añade la clave `window-save-state`: con `always`, al cerrar Bamboo se guardan los espacios de la barra lateral y sus pestañas, y al abrirlo se vuelven a crear, cada pestaña con una shell nueva en la carpeta en la que estaba. **Por defecto es `never`**: solo se activa escribiéndola en el `.conf`.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| El texto de las pestañas (pantalla e historial) y los programas que corrían | No se pide: cada pestaña abre una shell nueva (decisión 1) |
| Guardar mientras Bamboo está abierto, para sobrevivir a un cierre forzado | Más adelante, si se pide (decisión 2) |
| Visibilidad y lado de la barra lateral | La visibilidad es `sidebar-visible` (H9.8) y el lado (`sidebar-position`) aún no existe; el ancho y si está replegada ya se recuerdan siempre (H9.6) |
| Restaurar con el valor `default` de Ghostty (lo que diga macOS) | No se pide |

## Requisitos

**Configuración (`bamboo-config`)**
- **R1** `window-save-state = always | never`, por defecto `never` (decisión 3). Un valor desconocido avisa como cualquier línea mal escrita y deja `never`. Se aplica al guardar el archivo: cuenta lo que diga al cerrar Bamboo y al abrirlo.
- **R2** `never` solo afecta a los espacios y las pestañas: el tamaño y el sitio de la ventana y el ancho de la barra lateral se siguen recordando como hasta ahora.

**Guardar (`bamboo-app`)**
- **R3** Con `always`, al cerrar Bamboo (`cmd+q`, el botón rojo, el cierre de sesión de macOS) se guardan, en orden, los espacios con su nombre manual, el color de su icono y su pestaña activa, y en cada uno sus pestañas con su nombre manual y su carpeta, además del espacio activo. La carpeta es la última que la shell dijo con `OSC 7` si es de este Mac, o si no la que el sistema da de la shell.
- **R4** Si Bamboo se cierra porque se cerró su última pestaña, no queda nada que restaurar y lo guardado se borra.
- **R5** Con `never`, al cerrar Bamboo se borra lo que hubiera guardado de una vez anterior: no queda en el disco una lista de carpetas que ya no se usa.
- **R6** Se guarda en `session.conf`, junto al estado de H9.6 (`~/.local/state/bamboo/`), escrito de una vez (un archivo al lado que se renombra encima). Los nombres y las rutas se escriben codificados (`%XX` para `%`, `=`, los blancos y los caracteres de control), así que una ruta o un nombre con espacios, `=` o saltos de línea vuelve tal cual (decisión 4).

**Restaurar (`bamboo-app`)**
- **R7** Con `always` y algo guardado, Bamboo abre con esos espacios y pestañas, en su orden, con sus nombres y colores, y muestra el espacio y la pestaña que estaban activos. Cada pestaña arranca su shell en su carpeta (decisión 5); si la carpeta ya no existe, donde diga `working-directory` (H10.3). Las pestañas que se restauran sin mostrarse no se marcan con la línea de actividad (H8.6, H10.4) hasta que se muestran por primera vez: lo único que escriben es el arranque de su shell.
- **R8** Lo guardado que no se entiende se ignora línea a línea; si no queda ninguna pestaña válida, o con `never`, Bamboo abre como hoy. Una pestaña cuya shell no arranca se salta, y un espacio sin pestañas no se crea.
- **R9** Un nombre de más de 256 caracteres se corta, como al renombrar (H8.5); se restauran como mucho 64 espacios y 256 pestañas en total, y lo demás se ignora.

**Documentación**
- **R10** Se actualizan `configuracion.md` (la clave y su defecto), `interfaz.md` (Estado persistente), la historia (lo que queda fuera) y la tabla de specs.

**Memoria**
- **R11** Guardar y restaurar no deja nada en memoria: lo leído se usa para crear las pestañas y se suelta. Cada pestaña restaurada cuesta lo mismo que una abierta con `cmd+t`.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Con `always` se restauran ventanas, pestañas y directorios | R1, R3, R6–R9 | Tests de `session.rs` (sin winit): formato y lectura de vuelta, nombres y rutas con espacios, `=`, `%` y saltos de línea, líneas inválidas, límites. Tests de qué carpeta se guarda (OSC 7 local, del sistema). Manual: dos espacios con nombre y tres pestañas en carpetas distintas, una renombrada; `cmd+q` y abrir: todo igual, con el espacio y la pestaña activos; una carpeta borrada entre medias | Pasa (tests de `session_state.rs`) y manual |
| Con `never` no se guarda nada | R1, R2, R4, R5 | Test de `bamboo-config` (defecto `never`, valores, error, plantilla). Manual: sin la clave, `cmd+q` y abrir empieza con una pestaña y no hay `session.conf`; pasar de `always` a `never` lo borra al cerrar; cerrar la última pestaña lo borra; el tamaño y el sitio se siguen recordando | Pasa (test de `bamboo-config`) y manual |
| Documentación | R10 | `configuracion.md`, `interfaz.md`, historia, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Se restaura la disposición, no el contenido**: espacios, pestañas, nombres, colores y carpetas, con shells nuevas. Guardar la pantalla y el historial de cada pestaña (como iTerm2) ocupa disco, puede guardar secretos que pasaron por la pantalla y no devuelve los programas que corrían.
2. **Se guarda solo al cerrar Bamboo**, como el tamaño de la ventana. Un cierre forzado (un fallo, `kill -9`, quedarse sin batería) no guarda nada y se restaura lo de la vez anterior. Alternativa: guardar también cada vez que cambian los espacios o las pestañas.
3. **Por defecto `never`**, y solo se cambia escribiendo la clave en `bamboo.conf`: no hay menú ni atajo. No cambia nada para quien no la escriba. `configuracion.md` decía `always` y se corrige.
4. **Un archivo propio, `session.conf`**, con líneas `window = …` y `tab = …` como el resto de archivos de Bamboo, en vez de añadirlo a `state.conf`, que se escribe siempre (R2) y no debería borrarse con `never`.
5. **Todas las shells arrancan al abrir**, como en iTerm2 y Ghostty: las pestañas de los espacios que no se ven tienen ya su shell lista. Alternativa: arrancarlas al mostrarlas por primera vez, más ligero al abrir pero con pestañas sin título ni carpeta hasta entonces.
6. **La rama sale de `main`** (`feat/restore-state`).
