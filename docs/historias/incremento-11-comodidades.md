# Incremento 11 — Comodidades

**Demo**: buscar en la salida, abrir una URL con `cmd+clic`, cerrar Bamboo y reabrirlo con todo restaurado.

**Depende de**: incremento 10.

## Historias

### H11.1 Búsqueda
Como usuario, quiero buscar texto en la salida con `cmd+f`.
- **CA**: resaltado de coincidencias y navegación siguiente / anterior.
- **CA**: busca también en el historial comprimido sin descomprimirlo todo a la vez.

### H11.2 Enlaces
Como usuario, quiero que las URLs sean clicables.
- **CA**: `cmd+clic` abre la URL detectada.
- **CA**: soporte de hipervínculos OSC 8.

### H11.3 Restaurar estado
Como usuario, quiero que al reabrir Bamboo se restauren mis ventanas y pestañas.
- **CA**: con `window-save-state = always` se restauran ventanas, pestañas, directorios, visibilidad, lado y ancho de la barra lateral. (El ancho y si está replegada se recuerdan siempre desde H9.6; la visibilidad es `sidebar-visible` y el lado aún no existe: ver la [spec](../specs/H11.3-restore-state/spec.md).)
- **CA**: con `never` no se guarda nada.

### H11.4 Notificaciones
Como usuario, quiero una notificación del sistema cuando termina un comando largo en segundo plano.
- **CA**: umbral de duración configurable.
- **CA**: solo si la pestaña o la ventana no está en primer plano.

### H11.5 Texto en composición
Como usuario, quiero ver la tecla muerta (`´`, `~`, `¨`) y el texto que compone el IME mientras escribo, antes de que se convierta en el carácter final.
- **CA**: al pulsar una tecla muerta se ve subrayada en la posición del cursor, y desaparece al componer el carácter.
- **CA**: igual en los campos de renombrar y de búsqueda.

## Control de memoria
- La búsqueda procesa el historial por bloques; el pico de memoria no supera el tamaño de un bloque descomprimido.
