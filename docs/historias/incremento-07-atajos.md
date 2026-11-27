# Incremento 7 — Atajos de teclado configurables

**Demo**: redefinir `copy`, `paste` y el tamaño de fuente en el `.conf` y usarlos sin reiniciar.

**Depende de**: incremento 6.

## Historias

### H7.1 Atajos por defecto
Como usuario, quiero atajos por defecto razonables para las acciones existentes.
- **CA**: copiar, pegar, tamaño de fuente, limpiar pantalla, buscar, recargar configuración y abrir configuración tienen atajo (ver [atajos.md](../atajos.md)).
- **CA**: los atajos habituales de edición de texto en macOS (`cmd+backspace`, `ctrl+backspace`, `alt+backspace`, `cmd+flecha izquierda/derecha` y `alt+flecha izquierda/derecha`) vienen por defecto, como `send_text`.
- **CA**: un atajo del usuario sobrescribe al de por defecto para la misma combinación.
- **CA**: en Linux, `cmd` se mapea a `ctrl+shift`.

### H7.2 Redefinición
Como usuario, quiero redefinir o desactivar cualquier atajo con `keybind =`.
- **CA**: `unbind` desactiva un atajo y `clear` quita todos los defaults.
- **CA**: los conflictos se reportan como aviso.
- **CA**: los cambios se aplican con la recarga en caliente.

### H7.3 Secuencias leader
Como usuario, quiero secuencias tipo `ctrl+a>c`.
- **CA**: la espera máxima es `keybind-sequence-timeout`.
- **CA**: un indicador visual muestra que hay una secuencia pendiente.
- **CA**: una tecla que no completa la secuencia cancela y se envía al PTY según corresponda.

### H7.4 Enviar texto
Como usuario, quiero enviar texto arbitrario con un atajo.
- **CA**: `send_text:<texto>` admite escapes (`\x1b`, `\n`, `\t`).

### H7.5 Introspección
Como usuario, quiero listar las acciones y los atajos activos.
- **CA**: `bamboo +list-actions` y `bamboo +list-keybinds` imprimen la lista vigente.

### H7.6 Abrir la configuración
Como usuario, quiero abrir el archivo de configuración con `cmd+,`.
- **CA**: se abre en `$EDITOR`; si no está definido, con la aplicación asociada al tipo de archivo.

### H7.7 Pantalla completa
Como usuario, quiero alternar la pantalla completa de la ventana con el atajo habitual del sistema.
- **CA**: `toggle_fullscreen` con `cmd+ctrl+f` en macOS (pantalla completa nativa) y `f11` en Linux.
- **CA**: es redefinible como cualquier otro atajo.

### H7.8 Avisos en pantalla
Como usuario, quiero un pequeño aviso abajo a la derecha de la ventana para lo que pasa y no tiene otro sitio donde verse.
- **CA**: mientras hay una secuencia de atajos pendiente ([H7.3](#h73-secuencias-leader)) el aviso muestra los pasos pulsados (`ctrl+a …`), y desaparece al acabar la secuencia.
- **CA**: al copiar la selección aparece un aviso breve («Copied») que desaparece solo.
- **CA**: el aviso se dibuja encima del terminal sin cambiar su contenido, su selección ni su tamaño, y se ve con cualquier fondo, también con `background-opacity` menor que 1.
- **CA**: sin aviso no hay coste: no se dibuja nada y el bucle de eventos no se despierta por él.

## Control de memoria
- La tabla de atajos y el trie de secuencias se construyen una vez y se comparten entre sesiones.
- El aviso de H7.8 son unas decenas de instancias y un texto; no crece con el uso.
