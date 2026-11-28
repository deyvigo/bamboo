# Spec H9.7 — Asomar la barra lateral

Historia: [incremento-09-barra-lateral.md](../../historias/incremento-09-barra-lateral.md#h97-asomar)

**Estado: Verificada**

## Alcance
Tres cambios en la barra lateral:
1. **Asomar.** Mientras se mantiene pulsado el atajo de `peek_sidebar`, la barra replegada se muestra desplegada **por encima** del terminal, sin cambiar su tamaño. Desaparece al soltar o al elegir una ventana.
2. **Desplazamiento con pilas.** Con más ventanas de las que caben, la lista se desplaza en vertical como la barra de pestañas de [H8.8](../H8.8-tab-bar-style/spec.md): con suavidad, con las entradas que salen por un borde apiladas en él y la activa fija en el borde. Hoy las entradas que no caben no se dibujan ni se pueden elegir con el ratón.
3. **Nombres en negrita.** El nombre (o la carpeta) de cada entrada se dibuja con la cara negrita de la fuente.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Ocultar la barra del todo (`sidebar-visible`) y asomarla desde ahí | Más adelante, con `sidebar-visible` |
| Asomar al acercar el puntero al borde de la ventana | No se hace |
| Arrastrar una entrada hasta un borde para que la lista se desplace | No se hace (como con las pestañas, H8.7) |
| Barra lateral a la derecha | [H9.3](../../historias/incremento-09-barra-lateral.md#h93-lado-configurable) |
| Encoger las entradas antes de desplazar, como las pestañas | No se hace (decisión 4) |

## Requisitos

**Acción (`bamboo-input`)**
- **R1** `Action::PeekSidebar` (`peek_sidebar`, «Shows the folded sidebar over the terminal while the shortcut is held»). Sale de `LATER_ACTIONS` y va después de `toggle_sidebar` en `ACTIONS`. Sin argumento. No es de `main_screen_only`.
- **R2** Atajo por defecto: `cmd+shift+p` (en Linux, `ctrl+shift+p`) (decisión 1). Se redefine y se desactiva como cualquier otra. Al final de una secuencia (`ctrl+a>p=peek_sidebar`) también vale: se mantiene la última tecla.

**Asomar (`bamboo-app`, `bamboo-render`)**
- **R3** Al pulsar el atajo con la barra **replegada**, la barra se despliega hasta el último ancho desplegado (el de `toggle_sidebar`) **por encima** del terminal y de la barra de pestañas: el terminal no cambia de columnas, filas ni posición, y el PTY no recibe ningún cambio de tamaño. Se anima como `toggle_sidebar` (`sidebar-animation`). Con la barra ya desplegada (o a medio arrastre por encima del mínimo), el atajo no hace nada.
- **R4** La barra asomada desaparece, con la misma animación, cuando:
  - se suelta la tecla del atajo o cualquiera de sus modificadores;
  - se elige una ventana (clic en una entrada, `next_workspace`, `previous_workspace`, `goto_workspace:N`);
  - se crea una ventana con el `+` o `new_workspace`;
  - la ventana de Bamboo pierde el foco.
  
  La repetición automática de la tecla mientras se mantiene no hace nada.
- **R5** Mientras está asomada, la barra se ve y responde como desplegada: entradas con su nombre, el botón `New Space`, el paso del ratón y el clic, la rueda (R10). La línea vertical no se arrastra (el ancho no cambia al asomar). Un `toggle_sidebar` mientras está asomada la deja desplegada de verdad (el terminal se redimensiona una vez, como en H9.2 R8) y ya no desaparece al soltar. (Desde [H9.8](../H9.8-hidden-sidebar/spec.md) R10, renombrar una ventana asomada ya no la despliega de verdad: queda asomada hasta terminar la edición.)
- **R6** El terminal sigue recibiendo las teclas que no son el atajo; el foco de teclado no cambia. El cursor del terminal tapado por la barra sigue parpadeando debajo.

**Desplazamiento con pilas (`bamboo-ui`)**
- **R7** El botón `New Space` se queda fijo arriba. Debajo, las entradas miden todas lo mismo (como hoy) y forman una columna que, si no cabe hasta el margen inferior, se desplaza: `scroll` en píxeles, limitado a lo que sobra. Sin desborde, todo es como hoy.
- **R8** **Pilas.** Una entrada que sale por arriba o por abajo se queda en ese borde, debajo de la siguiente, que se desliza por encima, sin asomar (como las pestañas, H8.8 R3). En la pila de arriba queda delante la de mayor índice; en la de abajo, la de menor. Cada entrada sabe qué tramo de ella se ve y si está en una pila.
- **R9** **La activa fija.** La activa está siempre delante de las demás; cuando el desplazamiento la saca por un borde se queda pegada a él, y las que llegan se detienen en su otro extremo (H8.8 R4).
- **R10** `Sidebar::hit` da la entrada de la parte que se ve; en una entrada de una pila que se ve menos de la mitad (y no es la activa), da «desplazar hacia arriba» o «hacia abajo». `scroll_showing(index)`: el desplazamiento más cercano al actual con el que la entrada `index` está en su sitio, fuera de las pilas.

**Dibujo (`bamboo-render`)**
- **R11** Una entrada en una pila no dibuja marca propia: su texto y su icono se desvanecen a medida que la tapan y no se dibujan si se ve menos de la mitad del icono (como H8.8 R10). Las animaciones de reordenar, abrir y cerrar ventanas de H9.4 siguen funcionando con el desplazamiento.
- **R12** El nombre o la carpeta de cada entrada se dibuja en **negrita**, en la activa y en las demás, con la cara negrita de la fuente de la barra (si la familia no la tiene, la normal, como en el terminal). El campo de renombrar ([H9.4](../H9.4-workspace-management/spec.md)) también. El texto `New Space` no cambia.

**Desplazar (`bamboo-app`)**
- **R13** Activar una ventana (clic, atajos, abrir, cerrar, al arrancar) desplaza la lista lo justo para que esté en su sitio, en 150 ms con salida suave. La rueda sobre la barra lateral desplaza una entrada por paso con esa animación; el trackpad, los píxeles del gesto vertical sin animación. Un clic en una pila desplaza una entrada hacia su lado. Desplazar no cambia la ventana activa. Al cambiar el alto de la ventana o el número de ventanas, el desplazamiento se limita.

**Documentación**
- **R14** Se actualizan `atajos.md` (`peek_sidebar` y su atajo), `interfaz.md` (asomar, desplazamiento, negrita), `memoria.md` y la tabla de specs. La historia H9.7 recoge los CA del desplazamiento y la negrita.

**Memoria**
- **R15** Asomar no reserva nada: es un ancho dibujado distinto del que usa el terminal. El desplazamiento guarda un `f32` y su animación, como la barra de pestañas. La lista de lugares de las entradas sigue siendo un `Vec` por disposición, que ya existe.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Acción y atajo | R1, R2 | Tests de `bamboo-input`: nombre, descripción, orden en los listados, atajo por defecto en las dos plataformas, no es de `main_screen_only`. Test de `bamboo-config`: la línea ya no se ignora | Pasa (tests de `bamboo-input` y `bamboo-config`) |
| Asomar y soltar | R3 a R6 | Tests de la lógica de asomar separada de winit (pulsar, repetir, soltar la tecla o un modificador, elegir ventana, perder el foco, `toggle_sidebar` a mitad, con la barra desplegada no hace nada). Manual: el terminal no cambia de columnas (`tput cols` antes y después) y el PTY no recibe `SIGWINCH`; elegir una ventana con el clic y con `cmd+ctrl+2` | Pasa (tests de `peek.rs`; manual del usuario) |
| Desplazamiento con pilas | R7 a R10 | Tests de `Sidebar` (sin desborde como hoy; pilas arriba y abajo sin asomar; orden delante/detrás; activa fija en los dos bordes; `hit` de entrada, de pila y del botón; `scroll_showing`) | Pasa (tests de `Sidebar` y de `stack`) |
| Dibujo | R11, R12 | Tests de la barra: entradas apiladas sin texto cuando se ven poco; el nombre con `bold`. Manual: 30 ventanas, rueda, trackpad, `cmd+ctrl+1`/`9`, `cmd+n`, reducir la ventana; replegada y asomada | Pasa (tests de la barra; manual del usuario) |
| Desplazar | R13 | Tests de la animación del desplazamiento y del límite. Manual (fila anterior) | Pasa (manual del usuario) |
| Documentación | R14 | `atajos.md`, `interfaz.md`, `memoria.md`, tabla de specs, historia | Hecho |
| Memoria | R15 | `footprint` con 30 ventanas, desplazando y asomando, en `memoria.md` | 125 MB con foco y 48 MB sin foco con 30 ventanas; el heap no crece (ver `memoria.md`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y test en local; CI al abrir la PR) |

## Decisiones que necesito que apruebes
1. **`cmd+shift+p` como atajo por defecto.** No lo usa ningún atajo de Bamboo, y los tests de la configuración ya lo usaban como ejemplo de `peek_sidebar`. La `p` de *peek*. Alternativa: sin atajo por defecto, como `rename_workspace`.
2. **Asomar solo con la barra replegada.** Desplegada ya se ve entera. Hasta que exista `sidebar-visible`, replegada es lo más oculta que puede estar.
3. **Soltar cualquier tecla del atajo la oculta**, también un modificador: es lo que se espera de «mantener pulsado» y evita que se quede asomada si se suelta primero `cmd`.
4. **Las entradas no encogen antes de desplazar.** Las pestañas reparten el ancho porque su texto es horizontal; en vertical, encoger las entradas las haría ilegibles y el icono dejaría de ser un cuadrado.
5. **La misma lógica de pilas que las pestañas, en vertical.** Se extrae de `TabStrip` a una función común de `bamboo-ui` que trabaja en un eje, y las dos barras la usan. Así no hay dos implementaciones que se separen.
6. **Negrita en todas las entradas, no solo en la activa.** La activa ya se distingue por su fondo y su borde; la negrita es para que los nombres se lean mejor sobre el fondo de la barra. `New Space` no es un nombre y queda normal.
7. **La rama sale de `main`** (`feat/peek-sidebar`).
