# Incremento 6 — Historial, selección y portapapeles

**Demo**: `cat` de un archivo largo, desplazarse hacia atrás, seleccionar texto y copiar/pegar.

**Depende de**: incremento 5.

## Historias

### H6.1 Desplazamiento
Como usuario, quiero desplazarme por el historial con rueda, trackpad (scroll suave) y teclado.
- **CA**: `scroll_up`, `scroll_down`, `scroll_to_top` y `scroll_to_bottom` disponibles.
- **CA**: al llegar salida nueva, la vista vuelve al final salvo que el usuario esté leyendo historial.

### H6.2 Selección y portapapeles
Como usuario, quiero seleccionar con el ratón y copiar o pegar.
- **CA**: arrastre, doble clic (palabra) y triple clic (línea).
- **CA**: bracketed paste activo cuando la aplicación lo pide.
- **CA**: aviso configurable al pegar varias líneas.

### H6.3 Historial de bajo consumo
Como usuario, quiero que un historial grande no dispare la memoria.
- **CA**: 10 000 líneas × 200 columnas ocupan ≤ 8 MB.
- **CA**: el ring buffer crece bajo demanda; los blancos finales no se guardan.
- **CA**: los bloques antiguos se comprimen con LZ4 y se descomprimen al desplazarse.
- **CA**: `scrollback-limit` se respeta.

### H6.4 Volcados enormes
Como usuario, quiero que `cat` de un archivo enorme no congele la interfaz.
- **CA**: el parseo ocurre en el hilo del PTY; el render se limita al vsync.
- **CA**: la interfaz responde (cerrar, cambiar de pestaña, `ctrl+c`) durante el volcado.

## Control de memoria
- Medir RSS antes y después de volcar 10 000 líneas × 200 columnas y registrar el resultado.
