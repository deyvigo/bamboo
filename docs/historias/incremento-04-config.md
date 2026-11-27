# Incremento 4 — Configuración `.conf` básica

**Demo**: editar `~/.config/bamboo/bamboo.conf`, guardar y ver cambiar fuente, tamaño y colores al instante.

**Depende de**: incremento 3.

## Historias

### H4.1 Archivo de configuración
Como usuario, quiero un archivo `.conf` con fuente, tamaño, colores, paleta, padding y cursor.
- **CA**: sin archivo, Bamboo arranca con los valores por defecto.
- **CA**: la ubicación respeta `$BAMBOO_CONFIG`, `$XDG_CONFIG_HOME` y `~/.config/bamboo/bamboo.conf`.
- **CA**: `bamboo +show-config --default` genera una plantilla comentada.

### H4.2 Recarga en caliente
Como usuario, quiero que los cambios se apliquen al guardar el archivo sin reiniciar.
- **CA**: los cambios son visibles en menos de 200 ms.
- **CA**: solo se regenera el atlas de glifos si cambia algo tipográfico.
- **CA**: las claves que requieren reinicio se indican en [configuracion.md](../configuracion.md) y en el aviso.

### H4.3 Errores claros
Como usuario, quiero mensajes claros con número de línea si escribo mal una clave o un valor.
- **CA**: aviso en la interfaz y en `bamboo +validate-config`.
- **CA**: el resto de la configuración sigue aplicándose.

### H4.4 Temas e include
Como usuario, quiero separar mi tema en otro archivo con `include` y elegir temas incluidos con `theme =`.
- **CA**: `include` admite rutas relativas al archivo que lo contiene y detecta ciclos.
- **CA**: al menos tres temas incluidos.

### H4.5 Transparencia
Como usuario, quiero transparencia y desenfoque del fondo.
- **CA**: `background-opacity` y `background-blur` aplicados sin afectar la legibilidad del texto.

### H4.6 Estilo del parpadeo del cursor
Como usuario, quiero elegir en el `.conf` cómo parpadea el cursor: `blink` o `expand`.
- **CA**: `cursor-blink-style` aplicado al arrancar y al guardar el archivo, sin cambiar el parpadeo cuando el cursor no parpadea.

### H4.7 Un solo velo de transparencia
Como usuario, quiero que con `background-opacity` menor que 1 la barra de título y el contenido tengan la misma transparencia, sin un corte entre las dos.
- **CA**: con `background-opacity = 0.8` y `background-blur = 30` no se ve un corte en el desenfoque entre la barra y el contenido, y con opacidad 1 todo se ve como antes.

## Control de memoria
- La configuración se carga una vez y se comparte por referencia; sin copias por sesión.
