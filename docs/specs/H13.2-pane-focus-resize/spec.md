# Spec H13.2 — Mover el foco y redimensionar paneles

Historia: [incremento-13-paneles.md](../../historias/incremento-13-paneles.md#h132-mover-y-redimensionar)

**Estado: Verificada**

## Alcance
El foco pasa al panel de al lado con el teclado (`focus_pane:left|right|up|down`), y el tamaño de los paneles se cambia con el ratón: arrastrando la línea que separa dos de ellos, como el borde de la barra lateral, o, con un modificador, con la rueda o el trackpad, o arrastrando con el botón derecho, sobre el panel. Los terminales toman su tamaño nuevo mientras cambia.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Redimensionar con el teclado (`resize_pane`) | No se pide: el usuario prefiere arrastrar (decisión 1) |
| Igualar los paneles, hacer zoom en uno, intercambiarlos | No se piden |
| Guardar las proporciones con `window-save-state` | Los paneles no se restauran ([H13.1](../H13.1-split-panes/spec.md), decisión 7) |

## Requisitos

**Mover el foco (`bamboo-ui`, `bamboo-input`, `bamboo-app`)**
- **R1** Acción nueva `focus_pane:left|right|up|down` (sin distinguir mayúsculas). Sin argumento, o con otro, la línea avisa como cualquier `keybind` mal escrito.
- **R2** Da el foco al panel vecino en esa dirección: de los paneles cuyo lado de enfrente toca el lado del activo en esa dirección (con la separación entre medias), el que más se solapa con él a lo largo de ese lado; a igualdad, el de más arriba o más a la izquierda. Sin vecino en esa dirección no pasa nada (no da la vuelta).
- **R3** Cambiar el foco con el teclado hace lo mismo que con un clic (H13.1 R9): el cursor, el color del borde, el título de la pestaña, la búsqueda y la composición pasan al panel nuevo.
- **R4** Atajos por defecto (decisión 2): `cmd+ctrl+←` `→` `↑` `↓` en macOS y `ctrl+alt+←` `→` `↑` `↓` en Linux.

**Redimensionar arrastrando (`bamboo-ui`, `bamboo-app`)**
- **R5** Cada división del árbol tiene una línea: la que corta su rectángulo, en el centro de la separación entre sus dos lados, a lo largo de todo ese rectángulo. Se agarra con el botón izquierdo en la separación o a menos de 3 pt de la línea (decisión 3); en un cruce, gana la división más interna. Encima, el puntero es el de redimensionar en columnas (línea vertical) o en filas (horizontal).
- **R6** Mientras se arrastra, la línea sigue al puntero y los paneles de los dos lados cambian su rectángulo y su borde en cada movimiento; la proporción de la división se guarda en el árbol, así que se mantiene al cambiar el tamaño de la ventana.
- **R7** Ningún panel de los dos lados se queda con menos de 10 columnas o 3 filas (como H13.1 R4): la línea se para en el límite aunque el puntero siga.
- **R8** Mientras se arrastra, cada terminal toma su número nuevo de filas y columnas, y su PTY su tamaño, cada vez que cambia, como al cambiar el tamaño de la ventana (decisión 4). Un movimiento que no cambia ninguna rejilla no redimensiona nada.
- **R9** Agarrar una línea no da el foco a ningún panel, no empieza una selección y no llega a los programas que usan el ratón. Cambiar de pestaña, de ventana o perder el foco mientras se arrastra termina el arrastre como si se soltara.

**Redimensionar con un modificador** (añadido a petición del usuario)
- **R11** Con el modificador (`cmd` en macOS, `alt` en Linux, sin otros) y más de un panel en la pestaña, sobre un panel:
  - la rueda o el desplazamiento con dos dedos mueve sus líneas más cercanas al puntero con los dedos: el desplazamiento horizontal mueve la vertical (su borde izquierdo o derecho, el más cercano) y el vertical la horizontal (su borde de arriba o de abajo). Un borde que es el de la zona del terminal no tiene línea: se mueve la del otro lado. No llega al programa ni recorre el historial;
  - pulsar el botón derecho y arrastrar mueve esas mismas líneas con el puntero hasta soltar, con el cursor de mover (o el de redimensionar si solo hay una línea), como Hyprland con `super`+clic derecho (decisión 6);
  - no cambia el foco, y valen los límites de R7 y el redimensionado de R8.

**El prompt al cambiar el ancho (`bamboo-term`)** (añadido tras probarlo: el prompt se duplicaba)
- **R12** Si al cambiar el número de columnas la shell está en su prompt (hay una marca `OSC 133;A` en la fila del cursor o encima, sin una `OSC 133;C` después), el terminal borra el prompt y lo que hay debajo antes del reflow y deja el cursor donde la shell espera encontrarlo: al principio del prompt, tantas filas más abajo como estaba de su comienzo. La shell, al recibir el tamaño nuevo, lo dibuja otra vez una sola vez. Sin marcas, con un programa en marcha o en la pantalla alternativa, nada cambia (decisión 7).

**Documentación**
- **R10** `atajos.md` (acción y atajos), `interfaz.md` (foco y arrastre), la historia (su CA de redimensionar pasa a arrastrar) y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `focus_pane:left\|right\|up\|down` | R1–R4 | Tests del vecino en el árbol (espiral, solapes distintos, sin vecino, con separación). Tests de la sintaxis y de los atajos por defecto en macOS y Linux. Manual: moverse por una espiral de cuatro paneles | Pasa: tests; manual |
| Redimensionar arrastrando la línea | R5–R7, R9 | Tests del árbol: la línea bajo un punto (separación, margen, cruces), arrastrar cambia la proporción, el límite de tamaño. Manual: arrastrar líneas verticales y horizontales, hasta el límite, y luego cambiar el tamaño de la ventana | Pasa: tests; manual |
| El PTY se redimensiona con el cambio | R8 | Manual: `tput cols` en los dos lados mientras y tras arrastrar; `vim` se redibuja al ritmo del arrastre | Pasa: manual |
| Modificador + rueda o botón derecho | R11 | Tests del árbol: las líneas de los bordes más cercanos al puntero, la posición de una línea. Manual: `cmd`+dos dedos en macOS; `alt`+clic derecho y `alt`+rueda en Linux | Pasa: tests; manual |
| El prompt no se duplica al estrechar | R12 | Tests del terminal (borra el prompt y conserva su marca, el cursor en la fila que espera la shell, también con el prompt en la última fila; nada cambia con un comando en marcha, sin marcas o con solo otra altura). Comprobado con el zsh del sistema, `.zshrc` real e integración de Bamboo: de 70 a 25 columnas y vuelta, con prompt de una y de dos líneas y con texto escrito, sin copias. Manual en la app | Pasa: tests; manual |
| Documentación | R10 | Archivos citados | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Redimensionar es arrastrar la línea entre paneles**, como el borde de la barra lateral, en lugar del `resize_pane:±N` de la historia: un número con signo no dice qué línea se mueve. La historia se ajusta.
2. **`cmd+ctrl+flechas`** para mover el foco (`ctrl+alt+flechas` en Linux, donde `cmd` es `ctrl+shift` y `ctrl+shift+flechas` ya es otra cosa). `cmd+alt+↑` `↓` siguen siendo `previous_workspace` y `next_workspace`.
3. **La zona para agarrar** es la separación (`pane-gap`) y 3 pt a cada lado de la línea, como el borde de la barra lateral (`SIDEBAR_EDGE_GRAB_PT`), así se puede agarrar también con `pane-gap = 0`.
4. **El terminal se ajusta mientras se arrastra**, a petición del usuario tras probarlo: la primera versión redimensionaba al soltar, como la barra lateral, y el texto saltaba de golpe. Ahora cada cambio de filas o columnas manda un `SIGWINCH`, como al cambiar el tamaño de la ventana.
5. **La rama sale de `main`** (`feat/pane-focus-resize`).
6. **Modificador**, a petición del usuario: el panel bajo el puntero, sin cambiar el foco. `cmd` + dos dedos en macOS (no lo usan ni Bamboo ni el sistema); en Linux `alt` + clic derecho arrastrando, como Hyprland pero sin `super`, que se queda el compositor, y `alt` + rueda. El clic derecho con el modificador también vale en macOS.
7. **Borrar el prompt antes del reflow**, como kitty y Ghostty con la integración de la shell: zsh, al recibir `SIGWINCH`, sube tantas filas como cree que ocupa su prompt con el ancho de antes y lo vuelve a dibujar; con el reflow el prompt ocupa otras filas y quedaba una copia por cada ancho intermedio. Un tema que escribe una línea desde `precmd` después de la marca (no desde `PROMPT`) la pierde al estrechar, porque zsh no la vuelve a escribir.
