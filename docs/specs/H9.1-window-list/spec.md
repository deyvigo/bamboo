# Spec H9.1 — Lista de ventanas

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h91-lista-de-ventanas)

**Estado: En curso**

## Alcance
Aparece una barra lateral a la izquierda con la lista de las **ventanas** (espacios de trabajo): cada ventana agrupa sus propias pestañas y la barra de pestañas de arriba muestra solo las de la ventana activa. Cada entrada es un rectángulo redondeado (6 pt de radio, menos que las píldoras de las pestañas) con la carpeta actual de su pestaña activa (`~`, `dev`, `ondesanmarcos`). Un clic en una entrada cambia de ventana. Para poder tener varias, esta historia trae ya `new_workspace` (`cmd+n`) y un botón `+` al pie de la barra.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Ocultar y mostrar la barra (`toggle_sidebar`), animación | [H9.2](../../historias/incremento-09-barra-lateral.md#h92-desplegar-y-ocultar-con-atajo) |
| Barra a la derecha (`sidebar-position`, `move_sidebar`) | [H9.3](../../historias/incremento-09-barra-lateral.md#h93-lado-configurable) |
| Renombrar, reordenar y cerrar ventanas; menú contextual | [H9.4](../../historias/incremento-09-barra-lateral.md#h94-gestión-de-ventanas) |
| `next_workspace`, `previous_workspace`, `goto_workspace:N` | [H9.5](../../historias/incremento-09-barra-lateral.md#h95-navegación-con-teclado) |
| Ancho configurable y redimensionar arrastrando | [H9.6](../../historias/incremento-09-barra-lateral.md#h96-ancho) |
| Directorio y estado de cada entrada (actividad, comando, código de salida) | Más adelante |

## Requisitos
**Modelo (`utrr-app`)**
- **R1** La aplicación tiene una lista de ventanas, cada una con sus pestañas y su pestaña activa, y una ventana activa. Al arrancar hay una, con una pestaña. Las ventanas no tienen nombre (llegará con renombrar, en H9.4).
- **R2** La barra de pestañas, los atajos de pestañas (`new_tab`, `close_tab`, `next_tab`, `goto_tab:N`…), el título de la ventana del sistema y lo que se escribe van a la ventana activa.
- **R3** Las pestañas de las demás ventanas siguen vivas: su shell corre, su salida se procesa y su título se actualiza. Si la shell de una de ellas termina, su pestaña se cierra.
- **R4** Una ventana que se queda sin pestañas desaparece de la lista; si era la activa, pasa a serlo la siguiente (o la anterior si era la última). La aplicación termina solo cuando no queda ninguna ventana.

**Barra lateral (`utrr-ui`, `utrr-render`)**
- **R5** La barra lateral ocupa toda la altura a la izquierda, con 200 pt de ancho, y una línea vertical de 1 pt del color del borde (el de la pestaña activa) la separa del resto, de arriba abajo. La barra de pestañas y el terminal empiezan a su derecha; el terminal se ajusta al ancho que queda.
- **R6** Las entradas se apilan desde arriba, empezando a la altura de la barra de pestañas (deja sitio a los botones de la ventana de macOS), con 6 pt de margen a los lados y 4 pt entre ellas. Cada una es un rectángulo redondeado de 6 pt de radio, tan alto como una pestaña, con una línea de texto centrada: la última carpeta del directorio de su pestaña activa (`~` en el directorio personal, `/` en la raíz), con el texto de la barra (85 %), cortada con `…`. Se actualiza junto con el título de la pestaña, 100 ms después de su salida.
- **R6b** A la izquierda de la carpeta, un icono cuadrado de 4 pt de radio, a 4 pt del borde de arriba, del de abajo y del izquierdo de la entrada, con la primera letra de la carpeta en mayúscula en el centro. Su color se elige al azar de una lista de 8 al abrir la ventana, distinto del de la ventana anterior, y no cambia. La letra es blanca, u oscura sobre los colores claros.
- **R7** La entrada de la ventana activa tiene el fondo del terminal, el borde de la pestaña activa y el texto en su color; las demás, el color de la zona de pestañas, sin borde y el texto atenuado. Con el puntero encima, una entrada inactiva muestra el borde.
- **R8** Al pie, un botón `+` de la misma forma y alto abre una ventana nueva.
- **R9** Si las entradas no caben, las que no caben no se dibujan (el desplazamiento de la lista queda para más adelante).

- **R13** La barra de pestañas sube a donde estaba la barra de título, ahora con 36 pt de alto y la zona de pestañas a 4 pt de los bordes de arriba y de abajo (antes 32 y 2), para que no quede pegada al borde de la ventana, y con las esquinas de las pestañas y de su zona de 6 pt, como las entradas (antes eran píldoras; el `+` sigue en un círculo): el contenido ocupa toda la ventana (`fullsize_content_view`) y el texto del título no se dibuja. Los botones de la ventana quedan sobre la parte de arriba de la barra lateral, encima de la primera entrada. Arrastrar desde un sitio vacío de arriba (la barra lateral fuera de sus entradas, la barra de pestañas fuera de pestañas y botones) mueve la ventana.

- **R14** El texto de la barra de pestañas y de la barra lateral tiene un tamaño propio: un 85 % de `font-size` más 1 pt (el atajo, a la fuente entera de las barras). Usa la familia, los pesos y las features del terminal, sin `line-height` ni `letter-spacing`. `cmd +`, `cmd -` y `reset_font_size` no lo cambian; recargar la configuración con otro `font-size`, familia, pesos o features, sí.

**Acciones (`utrr-input`, `utrr-app`)**
- **R10** `new_workspace` (`cmd+n` en macOS, `ctrl+shift+n` en Linux) y el `+` crean una ventana con una pestaña nueva al final de la lista y la activan.
- **R11** Un clic en una entrada activa esa ventana: la barra de pestañas muestra sus pestañas y el terminal su pestaña activa, que toma el tamaño del terminal.

**Documentación**
- **R12** Se actualizan `interfaz.md`, `atajos.md` y la tabla de specs. `memoria.md` no cambia: lo nuevo son unas pocas instancias por entrada y el atlas de la fuente de las barras (512 × 512, un byte por píxel: 256 KB; el de color solo si un título tiene emoji).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La entrada activa está resaltada | R5 a R9, R6b | Tests de la disposición de la barra lateral (entradas, `+`, `hit`, las que no caben), de su dibujo (radio, colores de activa e inactiva, iconos y su letra, textos, hover, nombre largo), del color al azar del icono y de GPU (grid y barra de pestañas corridos, píxeles de las entradas). Manual: tema claro y oscuro | Tests en verde; manual pendiente |
| Un clic cambia el conjunto de pestañas | R1 a R4, R11 | Los tests de `Tabs` cubren a qué ventana se pasa al quitar una (la lista de ventanas es un `Tabs`); el resto vive en `Gui`, que necesita una ventana del sistema. Manual: dos ventanas con pestañas distintas, cambiar con clic, salida y títulos de la ventana que no se ve, cerrar la última pestaña de una y de la última | Pendiente |
| Crear ventanas | R10 | Tests de `new_workspace` en los atajos (ya no es una acción de un incremento posterior). Manual: `cmd+n` y `+` | Tests en verde; manual pendiente |
| Pestañas en la barra de título | R13 | Manual: un clic sintético a 16 pt del borde superior en el `+` de las pestañas abre una pestaña (la barra del sistema no se queda el clic), y arrastrar desde arriba de la barra lateral mueve la ventana (comprobados con eventos de `CGEvent`). Los avisos de configuración, que iban en el título, se ven solo con `utrr +validate-config` (y en el registro), como decidió el usuario | Hecho |
| Texto de las barras propio | R14 | Test de GPU: con la fuente de las barras puesta, cambiar el tamaño del terminal no cambia su celda, el alto de la barra ni la línea de la barra lateral; cambiar la escala sí. Manual: `cmd +` y `cmd -` | Tests en verde; manual pendiente |
| Documentación | R12 | `interfaz.md`, `atajos.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | En local en verde; CI pendiente |

## Decisiones
1. **Crear ventanas en H9.1**: sin ellas la lista tendría siempre una entrada y no se podría probar el cambio. H9.4 se queda con renombrar, reordenar, cerrar y el menú.
2. **Solo la carpeta** en cada entrada, como pidió el usuario tras ver la primera versión (nombre `Window N` y título de la pestaña): es lo que distingue una ventana de otra; la ruta entera no cabe.
3. **Radio de 6 pt**: las entradas son tarjetas, no píldoras; es el radio de la primera versión de las pestañas.
4. **La ventana activa guarda sus pestañas donde hoy están las de la aplicación** y las demás en su entrada: cambiar de ventana es intercambiarlas, y el resto del código de pestañas no cambia.
5. **La rama sale de `main`** (`feat/window-list`).
