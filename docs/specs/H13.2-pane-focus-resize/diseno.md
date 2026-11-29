# Diseño H13.2

Enlaces: [spec](spec.md), [H13.1](../H13.1-split-panes/spec.md) (paneles), [H9.2](../H9.2-sidebar-collapse/spec.md) (arrastre del borde de la barra lateral).

## Piezas
```
bamboo-ui      panes.rs: Side { Left, Right, Up, Down };                                     R2, R5–R7
                   PaneTree::neighbor(area, gap, side) -> Option<PaneId>;
                   PaneTree::divider_at(area, gap, point, grab) -> Option<Divider>;
                   PaneTree::drag(divider, area, gap, position, fits)
bamboo-input   Action::FocusPane(PaneSide); `focus_pane:<side>`; atajos por defecto           R1, R4
bamboo-ui      PaneTree::edge_dividers(id, area, gap, point) -> [vertical, horizontal];      R11
                   PaneTree::divider_position(divider, area, gap)
bamboo-app     focus_pane(side) usa focus_pane(id) de H13.1;                                   R3, R5–R9, R11
                   pane_drag: Option<PaneDrag { líneas con su posición inicial, punto de
                   partida, botón }>; el cursor; en cada movimiento, layout_panes()
```

## Vecino
Con los rectángulos de `rects(area, gap)`, un panel está a la derecha del activo si su borde izquierdo está entre el borde derecho del activo y ese borde más `gap` + 1 px (los cortes se redondean al píxel). Entre los que lo están, se elige el que más se solapa en vertical con el activo; a igualdad, el primero en el orden de `ids()`, que es el de más arriba o más a la izquierda dentro del árbol.

## Línea
Un `Divider` es el camino desde la raíz hasta la división (`Vec<bool>`: primero o segundo hijo en cada nivel), más su dirección. Su línea está en `rect.x + round(rect.width × ratio)` (o en `y`) del rectángulo de la división antes de la separación, que es justo el centro del hueco entre sus dos lados. `divider_at` recorre el árbol y se queda con la división más profunda cuya línea está a menos de `max(gap / 2, grab)` del punto, dentro del largo de su rectángulo.

## Arrastrar
`drag` pone `ratio = (pos − rect.x) / rect.width` y comprueba con `fits` todas las hojas de esa división. Si alguna no cabe, busca por bisección (20 pasos) la proporción más cercana al puntero, entre la de antes y la pedida, con la que caben todas. Si la de antes tampoco cabe (la ventana se encogió), no se mueve.

Cada línea arrastrada guarda dónde estaba al empezar; en cada movimiento va a esa posición más lo que se movió el puntero en su eje, así la línea no salta al agarrarla y el botón derecho mueve dos a la vez. Después se llama a `layout_panes()`, que redimensiona cada sesión (y su PTY) solo si cambian sus filas o columnas (`Session::resize` no hace nada si no).

## Bordes del panel
`edge_dividers` baja por el camino hasta la hoja: en cada división anota, por eje, si la hoja está en su primera parte (la línea es su borde derecho o de abajo) o en la segunda (izquierdo o de arriba); la más profunda de cada una es la del borde. De las dos de cada eje se queda con la del borde más cercano al puntero, o con la que haya. La rueda suma su desplazamiento (en píxeles; una muesca es una celda) a `divider_position`, que no redondea al píxel para que los desplazamientos pequeños del trackpad se acumulen en la proporción.

## Orden
1. `panes.rs`: `neighbor`, `divider_at`, `drag`, con tests.
2. `focus_pane` en `bamboo-input` con tests; atajos por defecto.
3. App: `focus_pane`; luego el arrastre (cursor, pulsar, mover, soltar).
4. Documentación.
