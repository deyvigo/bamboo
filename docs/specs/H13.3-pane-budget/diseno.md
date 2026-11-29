# Diseño H13.3

Enlaces: [spec](spec.md), [H12.2](../H12.2-memory-budget/spec.md) (`bamboo-bench memory`), [H13.1](../H13.1-split-panes/spec.md) (`PaneView`), [memoria.md](../../memoria.md).

## Piezas
```
bamboo-render  OffscreenGrid::set_panes(&[PaneLayout], focused);                               R1
                   OffscreenGrid::frame_panes(focused: &mut Terminal, others: &mut [(id, &mut Terminal)]);
                   cell_size() y grid_origin() para colocar los paneles
               test: cambiar de pestaña suelta las vistas                                        R5
bamboo-bench   fases per-pane y pane-open-close con sus límites, fuera de la línea base;       R2–R4
                   "skip" sin GPU
```

## Paneles en el banco
Un panel del banco es lo que la app tiene por panel: una sesión (`Terminal` y PTY con `cat`, con sus hilos) y su vista en el renderer. Los 8 paneles de `per-pane` se colocan en 2 filas de 4, cada uno de 25 × 50 celdas, a partir del origen de la rejilla; sin separación ni bordes (no cambian lo que cuesta un panel: los bordes son 28 bytes cada uno). El primer panel es el que tiene el foco y conserva su sesión, que pasa a 25 × 50.

## Límites y GPU
Las dos fases se escriben con las demás, pero `memory_phases` no las devuelve para `--check` ni `--write`: cada una termina con error si pasa su límite (`PANE_BUDGET_MB`, `ROUND_GROWTH`), y ese error hace fallar `bamboo-bench memory` en cualquier modo. Sin GPU, `memory-phase` imprime `skip <motivo>` y la fase se escribe como saltada.
