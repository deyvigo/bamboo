# Incremento 2 — Colores y cursor

**Demo**: prompt con colores, `ls --color`, un script de prueba truecolor y cambios de forma del cursor.

**Depende de**: incremento 1.

## Historias

### H2.1 Colores y estilos
Como usuario, quiero ver colores (16, 256 y truecolor), negrita, cursiva, subrayado (incluido rizado y con color), tachado e inverso.
- **CA**: SGR completo, incluidos `38;2` / `48;2` y `58` (color de subrayado).
- **CA**: pasan los scripts de prueba de colores.
- **CA**: los estilos se internan en una tabla compartida por sesión; las celdas guardan solo el índice.

### H2.2 Cursor
Como usuario, quiero que el cursor cambie de forma (bloque, barra, subrayado) cuando la shell lo pida y que parpadee.
- **CA**: DECSCUSR aplicado en cambios de forma y parpadeo.
- **CA**: el parpadeo no fuerza redibujar nada más que el cursor.
- **CA**: el cursor se muestra hueco cuando la ventana pierde el foco.

### H2.3 `option` como Meta
Como usuario, quiero que `option` funcione como Meta para atajos de zsh como `alt+b` y `alt+f`.
- **CA**: `macos-option-as-alt` acepta `true`, `left`, `right` y `false`.
- **CA**: con `false`, `option` compone caracteres especiales del teclado.

## Control de memoria
- Verificar con `dhat` que la tabla de estilos no crece de forma ilimitada (se deduplican estilos iguales).
