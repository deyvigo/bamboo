# Spec H7.8 — Avisos en pantalla

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h78-avisos-en-pantalla)

**Estado: Verificada**

## Alcance
Un aviso pequeño abajo a la derecha de la ventana, dibujado encima del terminal, para lo que pasa y no tiene otro sitio donde verse. Esta historia lo usa para dos cosas: los pasos de una secuencia pendiente ([H7.3](../H7.3-key-sequences/spec.md)), que hoy van en el título de la ventana, y un «Copied» breve al copiar la selección.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Otros avisos (tamaño de fuente, configuración recargada, errores de la configuración) | No se hace aquí; el mecanismo los admite después |
| Avisos con esquinas redondeadas, sombra o animación de entrada y salida | No se hace (decisión 1) |
| Configurar la posición o los colores del aviso | No se hace |
| Varios avisos a la vez (una pila) | No se hace: se ve uno (R7) |

## Requisitos
**Dibujo (`bamboo-render`)**
- **R1** `Renderer::set_notice(Option<&str>)` pone o quita el aviso. El aviso son celdas en un **buffer propio**, dibujadas después de la rejilla y del cursor con el mismo shader. No toca las instancias de la rejilla, el terminal, la selección ni el tamaño de la rejilla: quitar el aviso deja ver la rejilla tal como estaba, sin reconstruir filas.
- **R2** **Posición**: la última fila de la rejilla, pegado al borde derecho. El texto lleva un espacio a cada lado (` Copied `). El ancho máximo es el menor entre 32 celdas y las columnas de la rejilla; un texto más largo se corta y acaba en `…`. Con menos de 3 columnas no se dibuja.
- **R3** **Colores**: los de por defecto invertidos (el texto en el color de fondo del terminal y el fondo en el color del texto), **opacos** aunque `background-opacity` sea menor que 1. No cambian con `DECSCNM` ni con la selección. Así el aviso contrasta con cualquier tema y se ve sobre un fondo translúcido.
- **R4** Los glifos salen del mismo atlas, en la cara normal, con el texto entero moldeado de una vez (un carácter ancho ocupa dos celdas). El aviso se reconstruye cuando cambia el texto y cuando cambia lo que lo dibuja: el atlas se vacía, la fuente, el tamaño, los colores o el número de filas o columnas.
- **R5** **Sin aviso no hay coste**: el buffer del aviso se crea con el primer aviso y se reutiliza (unas decenas de instancias). Sin aviso no hay llamada de dibujo para él ni se sube nada.

**Estado (`bamboo-app`, sin winit, con el reloj como argumento)**
- **R6** `Notices` decide qué aviso se ve: `set_sequence(Option<String>)`, `flash(text, now, duration)` (un aviso con plazo `now + duration`), `current() -> Option<&str>`, `deadline()` y `expire(now) -> bool` (dice si el aviso cambió).
- **R7** Se ve **uno**: el de la secuencia pendiente si la hay; si no, el breve mientras no venza. Un aviso breve nuevo sustituye al anterior y renueva el plazo. Un aviso breve que vence mientras hay una secuencia pendiente no cambia lo que se ve.

**Aplicación (`bamboo-app`)**
- **R8** **Secuencia**: mientras el `Sequencer` tiene pasos pendientes, el aviso muestra `pending_text()` (`ctrl+a …`). Desaparece al acabar la secuencia por cualquier motivo (acción, tecla que la cancela, `escape`, plazo, foco, recarga). **El título de la ventana deja de mostrar la secuencia** (R18 de H7.3): el aviso lo sustituye.
- **R9** **Copiar**: cuando `copy` copia algo, aparece «Copied» durante `notice-duration`. Sin selección no copia nada y no hay aviso. Con `notice-duration = 0` no aparece.

**Configuración (`bamboo-config`)**
- **R13** `notice-duration` (defecto `500ms`, recarga en caliente, fuera de `PENDING`): lo que dura un aviso breve, con la sintaxis de `keybind-sequence-timeout` (dígitos y `ms` o `s`; sin unidad, milisegundos), de `0` a `10s`. `0` desactiva los avisos breves; el de la secuencia se ve igual, porque dura lo que dura la secuencia. Un valor no válido avisa como las demás claves. `+show-config` lo escribe en la unidad mayor exacta y la plantilla trae el defecto. `Settings` guarda la duración y una recarga vale para el siguiente aviso.
- **R10** `about_to_wait` despierta en el plazo del aviso breve junto con el resto de plazos; al vencer, el aviso se quita y se pide un fotograma. Sin aviso breve no hay plazo ni temporizador. El renderer recibe el aviso solo cuando cambia.

**Memoria y documentación**
- **R11** El aviso no crece con el uso: un buffer de 32 instancias (creado una vez) y el texto actual. Se mide con un test del renderer que el buffer no existe antes del primer aviso.
- **R12** Se actualizan `atajos.md` (el indicador de las secuencias y el aviso al copiar), `configuracion.md` (`notice-duration`), `docs/ejemplos/bamboo.conf`, `memoria.md` y la spec de H7.3 (una nota en R18).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Mientras hay una secuencia pendiente el aviso muestra los pasos y desaparece al acabar | R6 a R8 | Tests de `Notices`: la secuencia tiene prioridad, desaparece al quitarla. Manual: `keybind = ctrl+a>c=copy`, pulsar `ctrl+a` (aviso `ctrl+a …`), después `c`, `x`, `escape` y esperar el plazo (el aviso se va); el título ya no cambia | Cumplido |
| Al copiar la selección aparece «Copied» y desaparece solo | R6, R7, R9, R10, R13 | Tests de `bamboo-config`: la clave (defecto, unidades, rango, `0`, errores, `+show-config`, plantilla). Tests de `Notices`: el plazo es la duración, `expire` antes y después, un aviso nuevo renueva el plazo. Manual: copiar con `cmd+c` y sin selección; `notice-duration = 2s` y `0` al guardar | Cumplido |
| Se dibuja encima sin cambiar el terminal, su selección ni su tamaño; se ve con cualquier fondo y con `background-opacity` menor que 1 | R1 a R4 | Tests del renderer (dibujo fuera de pantalla): los píxeles del aviso abajo a la derecha con los colores invertidos y opacos con opacidad 0,5; quitarlo deja los píxeles de antes sin reconstruir filas; texto largo cortado con `…`; rejilla estrecha; tras vaciar el atlas el aviso sigue bien | Cumplido ||
| Sin aviso no hay coste | R5, R10, R11 | Tests del renderer: sin aviso no hay buffer ni dibujo. Tests de `Notices`: sin aviso breve no hay plazo | Cumplido ||
| Documentación | R12 | `atajos.md`, `memoria.md`, spec de H7.3 | Cumplido ||
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones (aprobadas)
1. **El aviso son celdas de la rejilla** (R1, R2): la última fila, alineado a la derecha, con esquinas rectas. Reutiliza el shader, el atlas y el formato de las instancias (como el cursor), así que el texto sale igual de nítido que el del terminal y no hay shader nuevo. A cambio, mientras se ve tapa el final de la última fila (que suele ser el prompt). La alternativa, una «pastilla» flotante con esquinas redondeadas y su propio margen, necesita otro pipeline y otra forma de posicionar el texto, para un aviso que dura un segundo.
2. **Colores invertidos y opacos** (R3): contrastan con cualquier tema sin añadir claves de configuración, y un aviso translúcido sobre un fondo translúcido no se leería.
3. **El aviso sustituye al título como indicador de la secuencia** (R8), como dejó dicho H7.3: el título no muestra nada de la secuencia.
4. **«Copied» dura `notice-duration`, por defecto `500ms`** (R9, R13), y `0` lo desactiva. El máximo es `10s`: un aviso más largo tapa el prompt demasiado tiempo.
5. **Un solo aviso a la vez y la secuencia manda** (R7): la secuencia espera una tecla y es lo que el usuario necesita ver.
6. **La rama sale de `main`** (`feat/on-screen-notices`).
