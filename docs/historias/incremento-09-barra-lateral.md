# Incremento 9 — Barra lateral de ventanas

**Demo**: crear varias ventanas en la barra lateral izquierda, cada una con sus pestañas; ocultarla y mostrarla con `cmd+shift+b`; moverla a la derecha.

**Depende de**: incremento 8.

## Historias

### H9.1 Lista de ventanas
Como usuario, quiero ver a la izquierda (por defecto) la lista de mis ventanas, cada una con sus pestañas.
- **CA**: la entrada activa está resaltada.
- **CA**: hacer clic en una entrada cambia el conjunto de pestañas mostrado arriba.
- **CA**: cada entrada es un rectángulo redondeado (menos que las pestañas) con la carpeta actual de su pestaña activa.
- **CA**: `new_workspace` y un botón `+` crean ventanas (adelantado de H9.4 para poder probar la lista).

### H9.2 Desplegar y ocultar con atajo
Como usuario, quiero desplegar y ocultar la barra lateral con un atajo de teclado.
- **CA**: `toggle_sidebar` (por defecto `cmd+shift+b`, redefinible).
- **CA**: la animación sigue `sidebar-animation`; con `0` es instantáneo.
- **CA**: el PTY se redimensiona una sola vez, al terminar la animación.
- **CA**: el foco de teclado permanece en el terminal.
- **CA**: replegada, la barra se queda en una columna de iconos tan ancha como alta es la barra de pestañas; la línea vertical se arrastra entre ese mínimo y el ancho de H9.1 (adelantado de H9.6, ver [H9.2](../specs/H9.2-sidebar-collapse/spec.md)).

### H9.3 Lado configurable
Como usuario, quiero elegir en qué lado aparece la barra y cambiarlo en caliente.
- **CA**: `sidebar-position = left|right`, con `left` por defecto.
- **CA**: `move_sidebar` y el cambio en el `.conf` invierten el layout sin reiniciar.
- **CA**: la barra de pestañas se reubica junto a la barra lateral.

### H9.4 Gestión de ventanas
Como usuario, quiero crear, renombrar, reordenar y cerrar ventanas.
- **CA**: menú contextual y atajos (`rename_workspace`, `close_workspace`). El `+` y `new_workspace` llegan con [H9.1](../specs/H9.1-window-list/spec.md).
- **CA**: reordenar arrastrando.

### H9.5 Navegación con teclado
Como usuario, quiero navegar entre ventanas solo con el teclado.
- **CA**: `next_workspace`, `previous_workspace` y `goto_workspace:N`.

### H9.6 Ancho
Como usuario, quiero redimensionar la barra arrastrando su borde.
- **CA**: el ancho se recuerda entre sesiones. Los límites y el arrastre llegan con [H9.2](../specs/H9.2-sidebar-collapse/spec.md).

### H9.7 Asomar
Como usuario, quiero asomar la barra oculta sin redimensionar el terminal.
- **CA**: `peek_sidebar` mantenido la muestra superpuesta; desaparece al soltar o al elegir una ventana.
- **CA**: con más ventanas de las que caben, la lista se desplaza con suavidad y las entradas se apilan en los bordes, como las pestañas ([H8.8](../specs/H8.8-tab-bar-style/spec.md)).
- **CA**: el nombre de cada ventana se dibuja en negrita.

### H9.8 Ocultar la barra lateral
Como usuario, quiero poder configurar que la barra lateral no se vea, sin perder sus atajos.
- **CA**: `sidebar-visible = false` oculta la barra: pestañas y terminal ocupan todo el ancho.
- **CA**: `peek_sidebar` (`cmd+shift+p`) la sigue asomando, y los demás atajos de ventanas funcionan igual; `toggle_sidebar` no hace nada mientras está oculta.

### H9.9 Recordar la posición
Como usuario, quiero que Bamboo se abra en el mismo lugar de la pantalla donde lo cerré.
- **CA**: al cerrar se guarda la posición de la ventana y al abrir vuelve a ella.
- **CA**: si esa posición ya no está en ninguna pantalla conectada, la ventana se abre donde la pone macOS.

## Control de memoria
- Las ventanas no visibles conservan solo el grid de sus pestañas.
- La barra se dibuja con el pipeline existente; sin texturas adicionales de gran tamaño.
