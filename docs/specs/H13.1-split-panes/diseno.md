# Diseño H13.1

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/spec.md) (pestañas), [H8.2](../H8.2-close-tabs/spec.md), [H12.1](../H12.1-latency/spec.md) (frames).

## Piezas
```
bamboo-ui      panes.rs (nuevo): PaneTree { nodos: Leaf(id) | Split { dir, ratio, a, b } },     R1, R2, R4, R6
                   split(focused, dir|Auto, rect) -> Result<id>, close(id) -> foco nuevo,
                   rects(area, gap) -> [(id, rect)], pane_at(point)
bamboo-input   acciones split, split_right, split_down, close_pane; atajos por defecto           R1, R5
bamboo-config  pane-border, pane-border-color, pane-border-inactive-color, pane-border-width,     R15
                   pane-border-radius, pane-gap
bamboo-render  PaneView: instance_buffer, cursor_buffer, filas aplicadas, selección, búsqueda,   R11, R14, R16
                   enlaces, preedit, origen y tamaño; GridRenderer: Vec<PaneView> + lo común;
                   prepare(queue, &mut [(PaneId, rect, &mut Terminal, focused)]);
                   bordes como instancias del pipeline de la barra
bamboo-app     Tab { panes: PaneTree, sessions: Vec<Session>, focused }; Tabs<Tab> en lugar de    R3, R7–R13
                   Tabs<Session>; el "terminal activo" es el del panel activo; el puntero
                   busca el panel bajo él (pane_at) para rueda, selección, enlaces y ratón
```

## Rectángulos
La zona del terminal (debajo de la barra de pestañas, a la derecha de la barra lateral) se reparte por el árbol: cada `Split` corta su rectángulo por `ratio` en su dirección. Cada hoja deja `pane-gap` alrededor (la mitad si el vecino es otro panel, para que entre dos quede `pane-gap`), dibuja su borde por dentro y pone `window-padding` entre el borde y el texto. Las filas y columnas salen del espacio que queda, como hoy con la ventana entera.

## Orden de la implementación
1. `panes.rs` con tests (sin tocar la app).
2. Claves y acciones con tests.
3. `PaneView` en el renderer con un solo panel: todo debe verse igual que hoy (tests del renderer en verde).
4. La app pasa a `Tab` con un panel; luego dividir, cerrar, foco y puntero.
5. Bordes.
