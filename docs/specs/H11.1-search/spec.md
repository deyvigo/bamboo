# Spec H11.1 — Búsqueda

Historia: [incremento-11-comodidades.md](../../historias/incremento-11-comodidades.md#h111-búsqueda)

**Estado: Verificada**

## Alcance
Hoy `cmd+f` (`search`) consume la tecla y no hace nada (H7.1). Esta historia abre con ella un campo de búsqueda sobre el terminal de la pestaña activa: mientras se escribe se resaltan las coincidencias en lo que se ve y se salta a la más cercana; `enter` y `shift+enter` recorren las demás, por la pantalla y por todo el historial, que se lee bloque a bloque sin descomprimirlo entero (H6.3).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Expresiones regulares, palabra completa, opciones de mayúsculas en el campo | Más adelante, si se piden (decisión 3) |
| Buscar en todas las pestañas o ventanas a la vez | No se pide |
| Marcas de las coincidencias en una barra de desplazamiento | No hay barra de desplazamiento |
| Recordar las búsquedas anteriores | No se pide |
| Buscar en Linux con otro atajo | El atajo por defecto ya existe en las dos plataformas (H7.1); el campo es el mismo |

## Requisitos

**Abrir y cerrar (`bamboo-app`, `bamboo-render`)**
- **R1** `search` (por defecto `cmd+f`) abre el campo de búsqueda en la pestaña activa: una caja en la esquina superior derecha del terminal, bajo la barra de pestañas, por encima del texto y sin cambiar las filas ni las columnas (decisión 1). Tiene el campo, el contador (`3/12`, `0/0` sin coincidencias, vacío sin texto) y nada más. Con el campo ya abierto, `search` selecciona su texto.
- **R2** Mientras está abierto, las teclas van al campo, como al renombrar una pestaña (H8.5): texto, `cmd+v`, `cmd+a`, flechas, borrar. `escape` lo cierra; también cambiar de pestaña o de ventana, cerrar la pestaña y un clic en el terminal. Al cerrarlo se quitan los resaltados; la vista se queda donde está y la coincidencia actual pasa a ser la selección del ratón, para copiarla con `cmd+c` (decisión 5).
- **R3** Al abrirlo de nuevo en la misma pestaña aparece con el último texto, seleccionado, y busca otra vez.

**Coincidencias (`bamboo-term`)**
- **R4** Se busca el texto tal cual, sin expresiones regulares. Si el texto no tiene mayúsculas, no se distinguen mayúsculas de minúsculas; si tiene alguna, sí (decisión 3). Un carácter ancho cuenta una vez y su mitad derecha no es texto; los blancos al final de una fila no cuentan.
- **R5** Una coincidencia puede cruzar filas que el texto partió por ancho (`WRAPLINE`), no un salto de línea real. El relleno de un carácter ancho que no cabía (`WRAP_PAD`) no es texto.
- **R6** En la pantalla normal se busca en el historial y la pantalla; en la alternativa (`vim`, `less`), solo en la pantalla.

**Recorrer (`bamboo-term`, `bamboo-app`)**
- **R7** Al cambiar el texto, la coincidencia actual es la primera que se encuentra desde la última fila de la vista hacia arriba (la más reciente de lo que se ve), y si no hay, hacia arriba por el historial y después desde abajo de la pantalla. Si no está a la vista, la vista se mueve para que quede en ella, a un tercio de la altura desde arriba.
- **R8** `enter` (y `cmd+g`) va a la coincidencia anterior, más antigua (hacia arriba); `shift+enter` (y `cmd+shift+g`), a la siguiente, más reciente. Al pasar de la primera se sigue por la última, y al revés (decisión 2). La vista se mueve como en R7 solo si la nueva no se ve.
- **R9** El contador dice la posición de la actual contando desde la más antigua y el total. Se calcula al cambiar el texto y al moverse; la salida que llega mientras tanto no lo cambia hasta el siguiente paso.
- **R10** La búsqueda lee el historial bloque a bloque: como mucho un bloque descomprimido más a la vez además de los dos que ya guarda la vista (H6.3), y no guarda la lista de coincidencias, solo la actual (línea absoluta y columnas) y el total.

**Resaltar (`bamboo-term`, `bamboo-render`)**
- **R11** Las coincidencias que se ven tienen el fondo `search-background` y la actual `search-current-background`; el texto pasa al color del fondo del terminal para que se lea (decisión 4). Se calculan con lo que muestra la vista en cada frame que cambia, así que siguen bien aunque llegue salida o se desplace la vista. La selección del ratón queda por debajo de los resaltados.
- **R12** Si la salida, el reflow o el historial que se descarta hacen que la actual ya no esté donde estaba, deja de resaltarse y el siguiente paso busca desde esa posición.

**Configuración (`bamboo-config`)**
- **R13** Claves nuevas `search-background` (por defecto el color 3 de la paleta) y `search-current-background` (por defecto `#ff9e64`), colores como los demás, que se aplican al guardar.

**Documentación**
- **R14** Se actualizan `atajos.md` (la acción y las teclas del campo), `configuracion.md` (las claves), `interfaz.md`, `memoria.md` y la tabla de specs.

**Memoria y rendimiento**
- **R15** Pico de memoria al buscar: un bloque descomprimido (128 filas) además de la caché de la vista. Estado por pestaña: el texto buscado (como mucho 256 caracteres), la coincidencia actual y el total. Contar en un historial de 10 000 filas de 200 columnas tarda menos de 30 ms en `release` (Apple M4), medido con un test ignorado como el de H6.5.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Abrir y cerrar el campo | R1–R3 | Tests de la lógica del campo (sin winit): abrir, volver a abrir con el texto seleccionado, cerrar por cada camino. Manual: `cmd+f`, escribir, `escape`; `cmd+f` otra vez; la caja no cambia `tput cols` ni `tput lines` | Pasa (tests de `searching.rs`) y manual |
| Coincidencias | R4–R6 | Tests de `bamboo-term`: mayúsculas según el texto, caracteres anchos, blancos finales, una coincidencia partida entre dos filas con `WRAPLINE` y no con salto de línea, `WRAP_PAD`, pantalla alternativa sin historial | Pasa (tests de `bamboo-term`) |
| Resaltado de coincidencias y navegación siguiente / anterior | R7–R9, R11, R12 | Tests de `bamboo-term`: la primera desde abajo de la vista, anterior y siguiente con la vuelta, la vista se mueve solo si no se ve, el contador; tras salida nueva y tras reflow. Tests de `bamboo-render`: colores de las coincidencias y de la actual, sobre la selección. Manual: `seq 1 5000` y buscar `42`; `enter` y `shift+enter`; un texto largo partido por el ancho | Pasa (tests de `bamboo-term` y `bamboo-render`) y manual |
| Busca también en el historial comprimido sin descomprimirlo todo a la vez | R10, R15 | Test de `bamboo-term` con un contador de bloques descomprimidos: buscar en un historial de muchos bloques no tiene nunca más de uno fuera de la caché. Test ignorado de tiempo (10 000 × 200) | Pasa (contador de bloques; 10 000 × 200 en unos 15 ms) |
| Configuración | R13 | Tests de `bamboo-config`: valores, error, plantilla, `+show-config` | Pasa (tests de `bamboo-config`) |
| Documentación | R14 | `atajos.md`, `configuracion.md`, `interfaz.md`, `memoria.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Una caja flotante arriba a la derecha**, sobre el terminal y sin redimensionarlo, como en Ghostty o iTerm2. Alternativa: una fila fija abajo, que quita una fila al terminal mientras está abierta.
2. **`enter` va hacia arriba (más antiguo) y `shift+enter` hacia abajo**, con vuelta al llegar al final. Se busca casi siempre en lo que ya pasó. Alternativa: al revés, como en un navegador (que empieza arriba).
3. **Texto literal y mayúsculas «inteligentes»**: sin mayúsculas en lo buscado no se distinguen; con alguna, sí (como `smartcase` de `vim`). Sin regex ni opciones en el campo, que se pueden añadir después.
4. **Dos claves de color nuevas**, `search-background` (amarillo de la paleta) y `search-current-background` (naranja), para que la actual se distinga y un tema pueda cambiarlas.
5. **Al cerrar, la coincidencia actual queda seleccionada**, para copiarla con `cmd+c` sin más. Alternativa: cerrar sin tocar la selección.
6. **La búsqueda es de la pestaña**: cambiar de pestaña cierra el campo, y cada pestaña recuerda su último texto (R3).
7. **No se guarda la lista de coincidencias**: los resaltados salen de lo que se ve y el contador de una pasada por el historial al cambiar el texto o al moverse. Así la memoria no depende de cuántas haya (buscar `e` en 10 000 filas), a cambio de recorrer el historial en cada paso (R15 lo acota).
8. **La rama sale de `main`** (`feat/search`).
