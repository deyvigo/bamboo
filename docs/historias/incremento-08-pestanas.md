# Incremento 8 — Pestañas

**Demo**: abrir varias pestañas con `cmd+t`, moverse con `cmd+1..9`, renombrar y reordenar.

**Depende de**: incremento 7.

## Historias

### H8.1 Abrir pestañas
Como usuario, quiero abrir pestañas en la barra superior, cada una con su propia shell.
- **CA**: `new_tab` crea una sesión nueva e independiente.
- **CA**: el botón `+` hace lo mismo.

### H8.2 Cerrar pestañas
Como usuario, quiero cerrar pestañas, con aviso si hay un proceso en ejecución.
- **CA**: `close_tab` cierra la pestaña activa.
- **CA**: si hay un proceso distinto de la shell, se pide confirmación.
- **CA**: al cerrar la última pestaña se cierra la ventana.

### H8.3 Cambiar de pestaña
Como usuario, quiero cambiar de pestaña con atajos y con clic.
- **CA**: `next_tab`, `previous_tab` y `goto_tab:N` funcionan.

### H8.4 Títulos
Como usuario, quiero títulos útiles en las pestañas.
- **CA**: el título sigue `tab-title-format` y se actualiza con OSC 0/2.

### H8.5 Renombrar y reordenar
Como usuario, quiero renombrar pestañas y reordenarlas arrastrando.
- **CA**: doble clic o `rename_tab` abre la edición del nombre.
- **CA**: un nombre manual tiene prioridad sobre el automático.

### H8.6 Actividad
Como usuario, quiero un indicador de actividad en pestañas en segundo plano.
- **CA**: se marca la pestaña que produce salida nueva o termina un comando.
- **CA**: el indicador desaparece al abrir la pestaña.

### H8.7 Muchas pestañas
Como usuario, quiero que con muchas pestañas estas se compriman y luego hagan scroll horizontal.
- **CA**: ancho mínimo configurable; flechas o scroll para el resto.

### H8.8 Estilo de la barra
Como usuario, quiero configurar el estilo de la barra de pestañas.
- **CA**: `tab-bar-height`, `tab-show-close-button` y colores desde el `.conf`, con recarga en caliente.

## Control de memoria
- Las pestañas inactivas no mantienen buffers de render ni instancias GPU; solo su grid.
- Cada pestaña adicional ≤ 2 MB.
- Abrir y cerrar 100 pestañas devuelve el RSS al inicial ±5 %.
