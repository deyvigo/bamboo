# Diseño H8.1

Enlaces: [spec](spec.md), [H7.8](../H7.8-on-screen-notices/diseno.md) (el aviso, que usa el mismo camino de dibujo), [H1.4](../H1.4-shell-exit/spec.md), [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md).

## Dónde se engancha
```
bamboo-input   Action::NewTab, "new_tab", cmd+t                                    R1
bamboo-ui      Tabs<T> { items, active }: push, activate, remove, active()         R2
             TabStrip::layout(count, columns), hit(col) -> Hit::{Tab(i), NewTab} R3
bamboo-render  GridSettings.tab_bar_pt                                             R4
             GridRenderer: uniformes en 3 bloques con offset dinámico             R4
               0 rejilla  origen (pad.x, barra + pad.y)
               1 fondo    quad (ancho de celda, alto de barra), origen (0, 0)
               2 texto    quad = celda, origen (0, (barra − alto de celda) / 2)
             tab_bar: { labels, active, dirty, bg/text buffers, instancias }     R5 a R7
             set_tab_bar, tab_bar_height, invalidate (cambio de pestaña)         R5, R12
bamboo-app     session.rs: Session { id, label, terminal, pty, output_pending,
                                   grid }                                         R8, R9
             UserEvent::Output(id), ShellExited(id, status)                      R8, R14
             Gui { tabs: Tabs<Session>, terminal: Arc del activo, ... }          R8
             new_tab, activate(i), close_session(id), each_terminal              R10 a R14
             clic en la barra: tab_bar_click                                     R11
```

## `bamboo-ui`
Sin dependencias. `Tabs<T>` es genérico para poder probarlo sin PTY; la aplicación lo usa con `Session`. `TabStrip` guarda un `Span { start, width }` por pestaña colocada y otro para el `+`. Con `columns` menor que el `+` no hay nada.

Ancho de una pestaña: `clamp((columns − 3) / count, 8, 24)`; se colocan `min(count, (columns − 3) / ancho)` pestañas.

## `bamboo-render`
- **Uniformes.** El bloque de siempre (40 bytes) se escribe tres veces en un buffer, cada una en un múltiplo de `min_uniform_buffer_offset_alignment` (256 en Metal). El bind group declara el buffer con `has_dynamic_offset` y tamaño de un bloque; `draw` pasa el offset de cada capa. El campo `cell` del bloque 1 es el tamaño del quad del fondo, no el de un hueco del atlas: por eso esa capa solo usa el hueco en blanco y el shader no lee el atlas para él (decisión 4).
- **Sin barra** (`tab_bar_pt = 0`, los tests de siempre) los bloques 1 y 2 se escriben igual pero no se dibujan, y el origen de la rejilla es el padding.
- **Alto.** `bar_height = max(round(tab_bar_pt × escala), alto de celda)` si `tab_bar_pt > 0`, si no 0. Se recalcula con la fuente, el tamaño, las métricas y la escala (los mismos sitios que reescriben los uniformes).
- **Construcción.** `write_tab_bar` calcula `columns = ceil(ancho / ancho de celda)`, `TabStrip::layout(labels.len(), columns)` y rellena dos `Vec<u8>` de instancias: una por columna en el fondo (glifo en blanco, color según R6) y una por celda con glifo en el texto. Las etiquetas se cortan con la misma función que el aviso (`fit_cells`, la de `notice_cells` generalizada) y se moldean con `font.shape` en la cara normal; un atlas lleno deja el glifo en blanco. Los buffers se crean con la primera barra y se recrean más grandes solo si hace falta.
- **Cuándo.** `tab_bar_dirty` se pone en `set_tab_bar` (si cambia algo), `set_surface_size` y donde se pone `notice_dirty` (lo que hace `force_all`, el atlas vaciado).
- **`invalidate()`**: `force_all` y `cursor_key = None`. Lo llama la aplicación al cambiar de pestaña: el siguiente `prepare` reconstruye todas las filas con el `Terminal` nuevo, y la selección y los cortes de ligadura se recalculan contra él.

## `bamboo-app`
- **`Session`** agrupa lo que hoy está suelto en `Gui`: `terminal`, `pty`, `output_pending`, y además `id: u64` (para los eventos), `label` (R9) y `grid` (el tamaño que tienen su `Terminal` y su PTY, para el ajuste perezoso de R12). `Session::spawn` es el `spawn_shell` de hoy más el `Terminal` configurado con los `Settings`.
- **`Gui.terminal`** sigue existiendo: es un `Arc` del `Terminal` de la activa, que se cambia al activar. Así todo el código que hoy hace `lock(&self.terminal)` no cambia. `write_to_shell` escribe en el PTY de la activa.
- **Eventos.** `Output(id)` baja el `output_pending` de esa sesión y envía sus respuestas; solo con la activa reinicia el parpadeo y pide fotograma. `ShellExited(id, status)` llama a `close_session(id)`, que devuelve si quedan pestañas; si no, `event_loop.exit()`.
- **Activar** (`activate(i)`): cancela la secuencia, informa del foco a la que se deja, cambia `Tabs`, `Gui.terminal`, ajusta tamaño si `session.grid != self.grid` (terminal y PTY), informa del foco a la nueva, reinicia `pointer` y `selector`, `renderer.invalidate()`, `set_tab_bar`, reinicia el parpadeo y pide fotograma.
- **Configuración.** En `apply_settings`, lo que hoy se aplica a `self.terminal` (celda, colores por defecto, historial, cursor) pasa por `each_terminal`.
- **Ratón.** `origin()` = `(pad.x, pad.y + barra)` sustituye al padding en `cell_at` y `drag_target`. Un botón pulsado con `y < barra` va a `tab_bar_click` y marca `bar_press`, que hace ignorar la suelta.
- **Tamaño.** `update_grid` y la ventana inicial y mínima restan o suman `renderer.tab_bar_height()`.

## Alternativas descartadas
- **Pestañas nativas** de macOS: decisión 1.
- **Un `GridRenderer` por pestaña**: rompe el presupuesto de memoria (buffers e instancias por pestaña).
- **La barra como una fila más de la rejilla** (como kitty): ata su alto al de la celda y obliga a restar una fila al `Terminal`; `tab-bar-height` (H8.8) no tendría sentido.
- **Un campo nuevo en los uniformes** para separar el tamaño del quad del hueco del atlas: con el hueco en blanco basta un `if` en el shader.
- **Ajustar todas las pestañas en cada `Resized`**: decisión 6.
