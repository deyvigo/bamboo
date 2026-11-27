# Diseño H10.4

Enlaces: [spec](spec.md), [H8.6](../H8.6-tab-activity/spec.md) (actividad de las pestañas), [H9.1](../H9.1-window-list/spec.md) (barra lateral), [H9.2](../H9.2-sidebar-collapse/spec.md) (replegar), [H9.7](../H9.7-peek-sidebar/spec.md) (asomar).

## Dónde se engancha
```
bamboo-app     background_output: marca la pestaña (activity::marks)          R1
               refresh_sidebar: SidebarEntry.activity = alguna pestaña marcada,
               salvo la ventana que se muestra                                 R2
               show_active_tab (ya existe): quita la marca de la activa        R3
bamboo-render  SidebarEntry { .., activity: bool }                            R5
               SidebarMetrics { .., activity: (ancho, color) }
               sidebar_shapes: la línea de cada entrada marcada                R5, R6
```

## `bamboo-app`
- `background_output(id)` ya busca la sesión en las ventanas ocultas. Ahora, además, si `!session.activity && activity::marks(now, session.left_at)`, pone `activity = true` y llama a `refresh_sidebar()`, solo cuando la marca es nueva.
- `left_at` ya se pone al dejar una ventana (`leave_window`, en su pestaña activa) y al dejar una pestaña; las demás pestañas de la ventana lo tienen de cuando se dejaron. La gracia de R1 sale sola.
- `window_marked(slot) -> bool` = `slot.tabs.iter().any(|s| s.activity)`, una función libre para probarla sin winit. Para la ventana activa, `refresh_sidebar` pone `false` sin mirar.
- Abrir una ventana (`enter_window` → `show_active_tab`) ya quita la marca de su pestaña activa. `refresh_tab_bar` llama a `refresh_sidebar`, así que la entrada se actualiza en el mismo paso.

## `bamboo-render`
- `SidebarEntry` gana `activity: bool`. `set_sidebar_entries` ya compara las entradas, así que un cambio de marca reconstruye la barra y nada más.
- En `sidebar_shapes`, tras la tarjeta de cada entrada (con el `Shape::Rows(Some(shown))` de esa entrada en vigor, que la corta a lo que se ve):
  ```rust
  if entry.activity {
      let (width, color) = metrics.activity;
      shapes.push(rect([size.0 - width, rect.y, width, rect.height], color));
  }
  ```
  La línea queda a la derecha de la tarjeta, que termina antes del borde (4 pt de margen), así que ninguna tarjeta la tapa.
- `write_tab_bar` pasa `activity_line_height(scale)` y el color de `tab_bar.activity_color`, el mismo que usa la barra de pestañas.

## Alternativas descartadas
- **Una marca propia en `WindowSlot`**: habría que ponerla y quitarla en paralelo a las de las pestañas, y al abrir la ventana no diría qué pestaña escribió.
- **Un punto o un borde en la tarjeta**: el usuario pidió la línea sobre la división.
