# Incremento 1 — Una shell que funciona

**Demo**: escribir `ls`, `echo hola` y `cd` y ver la salida como texto monocromo en la ventana.

**Depende de**: incremento 0.

## Historias

### H1.1 Shell en un PTY
Como usuario, quiero que al abrir Bamboo se lance zsh en un PTY para escribir comandos.
- **CA**: zsh arranca como shell de login.
- **CA**: teclas imprimibles, `enter`, `backspace`, flechas y `ctrl+c` llegan al PTY y funcionan.
- **CA**: la entrada de texto con acentos y caracteres Unicode llega correctamente.

### H1.2 Texto en una rejilla
Como usuario, quiero ver la salida de la shell como texto en una rejilla monoespaciada con una fuente por defecto.
- **CA**: rasterizado básico de glifos con atlas, sin ligaduras.
- **CA**: cursor de bloque visible en la posición correcta.
- **CA**: el grid usa `Cell` de 8 bytes (`char` + índice de estilo + flags).

### H1.3 Tamaño del terminal
Como usuario, quiero que al redimensionar la ventana la shell conozca el nuevo tamaño.
- **CA**: tras un resize, `tput cols` y `tput lines` reflejan el tamaño real (se envía `TIOCSWINSZ`).
- **CA**: el número de columnas y filas se calcula a partir de la celda y el padding.

### H1.4 Cierre de sesión
Como usuario, quiero que al salir de la shell (`exit`) se cierre la ventana.
- **CA**: el proceso hijo termina limpiamente y no quedan procesos huérfanos.

## Control de memoria
- Buffer de lectura del PTY fijo de 64 KB y hilo lector con pila de 256 KB.
- Registrar RSS con una sesión. **Objetivo: ≤ 35 MB.**
