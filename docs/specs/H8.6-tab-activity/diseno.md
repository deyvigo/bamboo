# Diseño H8.6

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/diseno.md) (las capas de la barra), [H8.5](../H8.5-rename-reorder-tabs/diseno.md).

## Dónde se engancha
```
bamboo-config  Config.tab_activity_color: Option<Color>, tab_activity_color()      R1
bamboo-render  Layer::BarLine = 3 (COUNT 4): quad (ancho de celda, grosor),         R2
               origen (0, barra − grosor)
             TabBar { activity: Vec<bool>, line_color, line buffer, instancias }
             bar_layout → columnas con línea; set_tab_activity(_color)
bamboo-app     Session { activity: bool, background_since: Option<Instant> }        R3, R4
             activity.rs: marks(now, background_since) -> bool (gracia)
             session_output → marca; show_active_tab → quita y anota la que se deja
             Settings.tab_activity: Rgb (en `colors`)
```

## `bamboo-render`
- **Grosor**: `max(1, round(2 × escala))` píxeles; el bloque de `BarLine` se escribe en `write_uniforms` con los demás, así que sigue a la escala y a la altura de la barra.
- **Instancias**: una por columna marcada, glifo en blanco y `bg` = color de la línea con alfa 255 (el shader pinta el hueco en blanco con `bg`). El buffer se crea con la primera línea, con capacidad de `columns`, y se rehace más grande si la ventana se ensancha, como los otros dos.
- `bar_layout` devuelve además las columnas de la línea, para probarlo sin GPU.

## `bamboo-app`
- `marks(now, since)`: `since` es cuándo la pestaña dejó de ser la activa; marca si no hay `since` o han pasado 300 ms. Función pura con tests.
- `session_output(id)`: si no es la activa y `marks`, `activity = true` y, si cambió, `refresh_tab_bar()`.
- `show_active_tab(previous)`: la nueva activa pierde la marca; la que se deja guarda `background_since = now`.
- `refresh_tab_bar` pasa `activity` de cada sesión.

## Alternativas descartadas
- **Un punto antes del título**: el usuario prefirió la línea (decisión 1).
- **El subrayado del texto (`decoration`)**: va bajo el texto, centrado en la barra, no en su borde, y solo donde hay letras.
