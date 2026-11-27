# Diseño H9.1

Enlaces: [spec](spec.md), [H8.8](../H8.8-tab-bar-style/diseno.md) (pipeline de la barra que se reutiliza).

## Dónde se engancha
```
bamboo-ui      SidebarBar { width, height, top, cell, scale }; Sidebar::layout(count,   R5 a R9
             bar) → Sidebar { entries: Vec<Rect>, new_window: Option<Rect> };
             hit(x, y) → Entry(i) | NewWindow
bamboo-input   Action::NewWorkspace ("new_workspace"), cmd+n / ctrl+shift+n         R10
bamboo-render  GridRenderer::set_sidebar(width_pt), set_sidebar_entries(&[SidebarEntry],  R5 a R8
             active), set_sidebar_hover; la barra de pestañas y el grid se corren
             `sidebar_width()` a la derecha
bamboo-app     windows: Tabs<WindowSlot>; WindowSlot { tabs: Tabs<Session> }  R1 a R4, R10, R11
```

## Disposición (`bamboo-ui`)
- `margin = 6 pt`, `gap = 4 pt`, `pad = 6 pt` (dentro de la entrada, arriba y abajo).
- Alto de una entrada y del `+`: el de una pestaña (`SidebarBar::entry`, que el renderer calcula con la misma función que las pestañas: la barra menos `BAR_INSET_PT` arriba y abajo). El texto va centrado en vertical.
- Entrada `i`: `[margin, top + i × (alto + gap), width − 2 × margin, alto]`.
- `+`: `[margin, height − margin − alto, width − 2 × margin, alto]`. Las entradas que pasarían del `+` (menos `gap`) no se colocan.
- `hit(x, y)`: el `+`, o la entrada que contiene el punto.

## Renderer
- `sidebar_width()` en píxeles (0 sin barra lateral). `grid_origin().0` suma ese ancho, y la escena de la barra de pestañas se calcula con `width − sidebar` y se corre `sidebar` a la derecha al escribir las instancias (rectángulos, recortes, `hole` y `zone`).
- Las entradas y el `+` van al mismo búfer de instancias de la barra, después de las de la barra de pestañas: `RectShape` con radio `6 pt` y `TextRun` con su propia fila (`TextRun::y`).
  - Activa: relleno `active` (el fondo del terminal), borde `border`. Inactiva: relleno `bar` (la zona de pestañas), sin borde; con hover, borde `border`.
  - La carpeta (`SidebarEntry::folder`) en `text` en la activa y en `dim` en las demás, cortada con `fit_cells` al ancho de la entrada menos `2 × pad`.
- `Session::folder` se rehace en `make_title` con `folder_name(cwd, home)` (`bamboo-ui`); un cambio de carpeta refresca la barra aunque el título no cambie.
- La barra lateral marca la barra sucia; sin entradas (o con ancho 0) no se dibuja nada.

## Aplicación
- `Gui::tabs` sigue siendo la lista de pestañas de la ventana activa. `windows: Tabs<WindowSlot>` guarda las demás; la entrada activa tiene la lista vacía mientras sus pestañas están en `Gui::tabs`.
- `activate_window(i)`: `mem::swap` entre `Gui::tabs` y `windows[activa].tabs`, `windows.activate(i)`, `mem::swap` con la nueva, `show_active_tab(None)` y `refresh_tab_bar()`.
- `new_window()`: crea la sesión como `new_tab`, mete la entrada al final y la activa.
- `close_session(id)`: busca en `Gui::tabs` y, si no, en las demás ventanas; quita la pestaña y, si la ventana queda vacía, la entrada.
- Cuando `Gui::tabs` se queda vacía: si hay otra ventana, se quita la activa y se activa la vecina; si no, la aplicación termina.
- `session_output(id)` busca también en las demás ventanas para actualizar títulos.
- El puntero: `x < sidebar_width` es la barra lateral (`hit`, hover); la barra de pestañas usa `x − sidebar_width`.
- `sync_size` y el tamaño mínimo restan y suman `sidebar_width`.

## Alternativas descartadas
- **Un `Tabs<Window>` con las pestañas dentro de cada ventana**: obliga a cambiar los ~50 usos de `self.tabs` por un acceso a la ventana activa, sin ganar nada en esta historia.
- **Un pipeline propio para la barra lateral**: el de la barra de pestañas ya dibuja rectángulos redondeados y texto en cualquier sitio.
