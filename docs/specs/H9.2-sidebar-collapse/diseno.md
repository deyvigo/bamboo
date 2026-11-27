# Diseño H9.2

Enlaces: [spec](spec.md), [H9.1](../H9.1-window-list/diseno.md).

## Dónde se engancha
```
bamboo-ui      SidebarWidth { current, target, from, start }: anima el ancho en points      R6 a R10
             (pura, con el instante dado); SIDEBAR_MARGIN_PT = 4; sidebar_edge_hit
bamboo-input   Action::ToggleSidebar ("toggle_sidebar"), cmd+shift+b / ctrl+shift+b          R6
bamboo-config  sidebar-animation (duración, 150ms)                                             R7
bamboo-render  set_sidebar(width_pt) ya existe; set_title_buttons(width_pt): la reserva de R5  R5
bamboo-app     sidebar: SidebarWidth; toggle, arrastre, cursor, un solo resize al final        R6 a R10
```

## Ancho animado (`bamboo-ui`)
- `SidebarWidth::new(max)`: desplegada al máximo. `value(now)`, `target()`, `animating(now)`.
- `animate_to(width, now, duration)`: desde el valor de ahora hasta `width`; con duración 0, salta. Curva `1 − (1 − t)³`.
- `set(width)`: salta sin animar (el arrastre). `expanded`: el último ancho por encima del mínimo, el que recupera el toggle.
- `toggle(min, now, duration)`: si el objetivo está por encima del mínimo, va al mínimo; si no, a `expanded`.

## Renderer
- La barra de pestañas empieza en `max(sidebar, botones)`, con `botones` 0 sin reserva. La línea vertical empieza en `y = 0` si `sidebar ≥ botones` y en el alto de la barra si no.
- Mientras se anima, la app da el ancho en cada frame con `set_sidebar` (que ya marca la barra sucia y reescribe los uniforms del grid).

## Aplicación
- `about_to_wait` pide frames mientras el ancho se anima; al acabar, `sync_size` (un solo `update_grid`).
- Puntero: a ±3 pt de la línea y por debajo de la barra de pestañas, `CursorIcon::ColResize`; al pulsar empieza el arrastre (`sidebar_drag`), al mover `set(x / escala)` acotado, al soltar `sync_size`.
- La reserva de los botones se da al renderer al arrancar y al cambiar a pantalla completa o salir de ella (`sync_size`).
