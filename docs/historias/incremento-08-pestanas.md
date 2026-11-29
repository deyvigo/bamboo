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
Como usuario, quiero una barra de pestañas cuidada: pestañas redondeadas, cada una con su atajo y su botón de cerrar, y un desplazamiento que no me haga perder la activa.
- **CA**: pestañas con las esquinas redondeadas; la activa con el borde resaltado y las demás sin borde ni fondo.
- **CA**: el título centrado, a su derecha el atajo de la pestaña (`⌘1` … `⌘9`) y, a su izquierda, una `×` que aparece al pasar el ratón y la cierra.
- **CA**: con muchas pestañas, la barra se desplaza con suavidad; las que salen por un borde se apilan en él y la activa se queda fija en el borde al llegar.
- **CA**: el `+` para abrir una pestaña está siempre a la derecha del todo.

### H8.9 Configurar la barra
Como usuario, quiero configurar el estilo de la barra de pestañas.
- **CA**: `tab-bar-height` y `tab-show-close-button` desde el `.conf`, con recarga en caliente. (El color de la zona, el del borde y su opacidad ya los da [H8.8](../specs/H8.8-tab-bar-style/spec.md).)

### H8.10 Fuente de las barras
Como usuario, quiero que la barra de pestañas y la barra lateral usen una fuente de interfaz, como Ghostty, distinta de la del terminal, y poder elegirla.
- **CA**: por defecto, las pestañas y la barra lateral usan la fuente del sistema (proporcional), no la del terminal.
- **CA**: `bar-font-family` en el `.conf` elige otra, con recarga en caliente.
- **CA**: los iconos que ponen los programas en el título (`✳`, `●`) no se cortan.

### H8.11 Bordes de las barras
Como usuario, quiero elegir cómo de redondeados y gruesos son los bordes de las barras y de los iconos de la barra lateral.
- **CA**: `bar-radius`, `bar-border-width`, `sidebar-icon-radius` y `sidebar-icon-border` desde el `.conf`, con recarga en caliente; sin ellas, el aspecto de hoy.
- **CA**: el `+` de las pestañas muestra su borde con el ratón encima, como `New Space`.
- **CA**: sobre el contenido de un panel el puntero es el de texto.
- **Nota**: correcciones pedidas por el usuario. Spec: [H8.11](../specs/H8.11-bar-borders/spec.md).

## Control de memoria
- Las pestañas inactivas no mantienen buffers de render ni instancias GPU; solo su grid.
- Cada pestaña adicional ≤ 2 MB.
- Abrir y cerrar 100 pestañas devuelve el RSS al inicial ±5 %.
