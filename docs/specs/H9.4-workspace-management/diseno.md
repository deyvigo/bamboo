# Diseño H9.4

Enlaces: [spec](spec.md), [H8.5](../H8.5-rename-reorder-tabs/diseno.md) (el campo de edición), [H9.1](../H9.1-window-list/diseno.md) (las ventanas).

## Dónde se engancha
```
bamboo-input   Action::CloseWorkspace (cmd+shift+w / ctrl+alt+shift+w),                 R1, R2
             Action::RenameWorkspace (sin atajo)
bamboo-render  SidebarEntry.folder → label (nombre o carpeta); set_sidebar_edit(          R4, R5
             Option<TabEdit>): el campo dibujado en la entrada, con el mismo `field_shapes`
bamboo-app     WindowSlot { id, name }; Renaming { target: Tab(SessionId) | Window(id) }  R3 a R9
             sidebar: doble clic (last_sidebar_click), arrastre (entry_drag)
             close_window(index) con closing::should_close_all; menu.rs (NSMenu)
```

## `bamboo-render`
- `SidebarEntry { label, icon }`: la app pone el nombre o la carpeta; la letra del icono sale de `label`.
- `set_sidebar_edit(Option<TabEdit>)` (el `index` es el de la entrada) marca la barra sucia si cambia. En `sidebar_shapes`, la entrada editada dibuja el campo en vez de `title_cells`.
- El dibujo del campo (`edit_view` + rectángulos y textos invertidos) sale del método `field` de las pestañas a una función libre `field_shapes(shapes, Field, …)` que usan las pestañas y las entradas.

## `bamboo-app`
- **Ventanas**: `WindowSlot` gana `id: u64` (para seguirla al reordenar o cerrar mientras se edita) y `name: Option<String>`. `refresh_sidebar` da `name` o la carpeta, y el `TabEdit` de la entrada editada.
- **`Renaming`** pasa a tener `target: RenameTarget { Tab(SessionId), Window(u64) }`. `refresh_tab_bar` y `bar_hit` miran solo los `Tab`; `refresh_sidebar` los `Window`. `commit_rename` pone el nombre en la sesión o en la ventana.
- **Empezar**: `start_window_rename(index)`; si `renderer.sidebar_label_cells()` (el sitio para el texto, como lo dibuja `sidebar_shapes`) es menos de tres celdas, `toggle_sidebar()` antes (la animación la despliega mientras se edita).
- **Ratón**: `sidebar_click` recuerda `(Instant, índice)` para el doble clic y pone `entry_drag: Option<usize>`; `cursor_moved` con él hace `sidebar_hit` y, sobre otra entrada, `windows.move_tab(from, to)` y `refresh_sidebar`. Al soltar se quita. Una pulsación sobre la entrada editada no termina la edición.
- **Cerrar**: `close_window(index)`. Reúne `foreground_process()` de sus pestañas (las de `self.tabs` si es la activa, si no las de su `WindowSlot`); `closing::should_close_all` pregunta con `dialog::confirm_close_space(detail)`. Si es la activa: quitar la edición si era suya, vaciar `self.tabs` y `remove_empty_window()`; si no: `windows.remove(index)` y `refresh_tab_bar`. Sin ventanas, la aplicación termina por el mismo camino que al cerrar la última pestaña.
- **Menú** (`menu.rs`, solo macOS): `context_menu(window, position, items) -> Option<MenuChoice>`. Una clase `BambooMenuTarget` (`define_class!`) con `choose:` guarda el `tag` del `NSMenuItem` elegido en un `thread_local`; `popUpMenuPositioningItem:atLocation:inView:` bloquea hasta que se cierra. La vista sale de `window_handle()` (`AppKit.ns_view`); el punto se pasa en points, con `y` invertida si la vista no es `isFlipped`. En el clic derecho sobre la barra lateral, `Gui` abre el menú y aplica la opción a esa entrada.

## Alternativas descartadas
- **Menú dibujado con la GPU**: decisión 1 de la spec.
- **`popUpContextMenu:withEvent:forView:`**: necesita el `NSEvent` del clic, que winit no da; `popUpMenuPositioningItem` solo necesita el punto.
- **Añadir `objc2-app-kit`**: el resto de la app usa `msg_send!` sobre `objc2`; para un menú no compensa otra dependencia.
