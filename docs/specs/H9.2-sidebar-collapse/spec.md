# Spec H9.2 — Replegar la barra lateral

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h92-desplegar-y-ocultar-con-atajo)

**Estado: Verificada**

## Alcance
La barra lateral se repliega hasta quedarse en una columna de iconos y se despliega otra vez, con `toggle_sidebar` (`cmd+shift+b`) y con una animación suave. Además, la línea vertical que la separa del terminal se arrastra para darle cualquier ancho entre el mínimo (replegada) y el máximo (el ancho de [H9.1](../H9.1-window-list/spec.md)). Arrastrar el borde, que la historia ponía en H9.6, llega aquí; recordar el ancho entre sesiones se queda en H9.6.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Recordar el ancho entre sesiones, `sidebar-width` | [H9.6](../../historias/incremento-09-barra-lateral.md#h96-ancho) |
| Ocultarla del todo, `sidebar-visible` | Más adelante |
| Barra a la derecha | [H9.3](../../historias/incremento-09-barra-lateral.md#h93-lado-configurable) |
| `peek_sidebar` | [H9.7](../../historias/incremento-09-barra-lateral.md#h97-asomar) |

## Requisitos
**Anchos**
- **R1** El ancho mínimo es el alto de la barra de pestañas (36 pt): una pestaña con su espacio hasta los bordes, de modo que replegada la barra es simétrica.
- **R2** El ancho máximo es el de H9.1, 200 pt. La barra arranca replegada, al mínimo, y la ventana se abre con ese ancho más el del terminal; el primer `toggle_sidebar` la despliega al máximo.
- **R3** El margen de las entradas y del `+` a los lados de la barra pasa de 6 a 4 pt, el mismo que hay de una pestaña a los bordes de su barra: replegada, cada entrada es un cuadrado de 28 pt con el icono en el centro.

**Contenido**
- **R4** A cualquier ancho, la carpeta de cada entrada se corta con `…` y, si no caben ni tres celdas, no se dibuja: replegada queda solo el icono con su letra. El `+` del botón de nueva ventana sigue centrado.
- **R5** Si la barra lateral es más estrecha que los botones de la ventana de macOS (78 pt), la fila de la barra de pestañas empieza después de ellos y la línea vertical empieza debajo de esa fila, para no cruzarlos. A pantalla completa, sin botones, no se reserva nada.

- **R5b** Una línea de 1 pt del color del borde recorre el borde inferior de la barra de pestañas, desde la línea vertical de la barra lateral (donde se cruzan, termina) hasta el borde derecho de la ventana. La línea de actividad de una pestaña queda por encima.
- **R5c** El botón de nueva ventana va arriba del todo, antes de la primera entrada, y muestra el `+` en el sitio de los iconos y, a su derecha, `New Space` en el de las carpetas; replegada la barra, solo el `+`, centrado.

- **R5d** En la fila de arriba de la barra lateral, a la izquierda de la línea vertical y a 6 pt de ella (como el `+` de nueva pestaña del borde derecho), un botón del tamaño de ese `+`, con el icono de una ventana con su barra lateral, hace lo mismo que `toggle_sidebar`. Desde después de H9.4 solo se dibuja el icono, sin el círculo que lo rodeaba. Si la barra es tan estrecha que el botón chocaría con los botones de la ventana (o con el margen, a pantalla completa), no se dibuja: replegada no está, y para desplegarla queda el atajo.

**Replegar y desplegar**
- **R6** `toggle_sidebar` (`cmd+shift+b` en macOS, `ctrl+shift+b` en Linux) repliega la barra si no lo está, y si lo está la despliega al último ancho que tuvo por encima del mínimo (al principio, el máximo).
- **R7** El cambio se anima durante `sidebar-animation` (por defecto `150ms`, con la curva de las pestañas, que frena al final); `0` lo hace al momento. Un `toggle_sidebar` durante la animación la invierte desde donde va.
- **R8** Mientras dura, el terminal y la barra de pestañas se desplazan con la barra sin cambiar de columnas; al terminar, el terminal toma su tamaño nuevo una sola vez (filas, columnas y PTY). El foco de teclado sigue en el terminal.

**Arrastrar**
- **R9** Con el puntero a 3 pt o menos de la línea vertical, por debajo de la barra de pestañas, el cursor pasa a ser el de redimensionar en horizontal, y arrastrar cambia el ancho entre el mínimo y el máximo, siguiendo al puntero. Al soltar, el terminal toma su tamaño nuevo una vez.
- **R10** Un arrastre que termina por encima del mínimo deja ese ancho como el que recupera `toggle_sidebar`.

**Documentación**
- **R11** Se actualizan `interfaz.md`, `atajos.md`, `configuracion.md` (`sidebar-animation`) y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `toggle_sidebar`, redefinible | R6 | Tests de los atajos por defecto y de su nombre | Hecho |
| Animación según `sidebar-animation`; `0` instantáneo | R7 | Tests de la animación del ancho (curva, fin, invertir) y de la clave en la configuración. Manual | Hecho |
| El PTY se redimensiona una sola vez | R8, R9 | En la app con eventos sintéticos: replegar, desplegar y cada arrastre dejan un solo `terminal resized` en el registro (80 → 99 → 80 columnas; arrastrar a 120 pt, 89) | Hecho |
| El foco sigue en el terminal | R8 | Manual | Hecho |
| Anchos y contenido | R1 a R5d | Tests de la disposición a ancho mínimo (cuadrados centrados, `+`) del botón `New Space`, del botón de replegar (posición y dibujo) y de GPU de la barra replegada y desplegada (reserva para los botones, líneas vertical y horizontal que se unen, sin carpeta). Manual: replegada y a mitad | Hecho |
| Arrastrar | R9, R10 | Tests de la zona de la línea, de los límites y de que solo cuenta donde se suelta. En la app: arrastrar a 120 pt, luego por debajo del mínimo, y desplegar vuelve a 120 pt | Hecho |
| Documentación | R11 | `interfaz.md`, `atajos.md`, `configuracion.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Hecho |

## Decisiones
1. **Replegar en vez de ocultar**, como pidió el usuario: replegada se siguen viendo las ventanas por su icono.
2. **Arrastrar el borde llega con H9.2**, porque los dos cambian el mismo ancho y comparten la animación; H9.6 se queda con recordarlo.
3. **Reservar el sitio de los botones** (R5): con 36 pt de barra los botones de la ventana taparían la primera pestaña.
4. **Sin reflow por frame** (R8): las columnas cambian una vez, al final, como decía la historia.
5. **Arranca replegada** (R2), como pidió el usuario tras usarla: deja más sitio al terminal, y las ventanas se siguen viendo por su icono.
