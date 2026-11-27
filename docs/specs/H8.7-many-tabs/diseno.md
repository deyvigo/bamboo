# Diseño H8.7

Enlaces: [spec](spec.md), [H8.1](../H8.1-open-tabs/diseno.md) (`TabStrip`).

## Dónde se engancha
```
bamboo-config  Config.tab_min_width: u32 (4..=24, defecto 12)                     R1
bamboo-ui      StripOptions { min_width, offset }                                 R2
             TabStrip { tabs, first, scroll_left, scroll_right, new_tab,
                        count }; hit → Tab | ScrollLeft | ScrollRight | NewTab
             offset_showing(index)                                              R3
bamboo-render  set_tab_strip(StripOptions); bar_layout y activity_columns         R4
             usan first + i como índice; runs de las flechas
bamboo-app     Gui.bar_offset; strip_options(); reveal_active() en               R5 a R7
             show_active_tab; clamp en refresh_tab_bar; flechas en
             tab_bar_click; rueda sobre la barra en mouse_wheel
```

## `bamboo-ui`
- **Sin desborde**: `count × min_width ≤ columns − 3`. Igual que hoy con `min_width` en lugar de 8; `first = 0`, sin flechas.
- **Con desborde**: `inner = columns − 3 − 2 × 3`; `visible = inner / min_width` (si es 0 no se coloca ninguna pestaña, solo el `+`); `width = clamp(inner / visible, min_width, 24)`; `first = min(offset, count − visible)`. Flecha izquierda en `0..3`, pestañas desde 3, flecha derecha tras la última, `+` tras ella.
- `offset_showing(index)`: `index` si está antes de `first`; `index + 1 − visible` si está después de la última vista; si no, `first`.

## `bamboo-app`
- `bar_offset` es lo que pidió el usuario; la disposición lo limita. Tras cada cambio que mueve el límite (`refresh_tab_bar`) se guarda el `first` resultante, para que una flecha siempre se mueva desde lo que se ve.
- **Rueda**: `bar_wheel: f64` acumula píxeles del trackpad; el paso es el ancho de una pestaña en píxeles. Con la rueda (`LineDelta`) cada paso es una pestaña. El signo: lo que en el terminal sube el historial mueve la barra hacia la izquierda.

## Alternativas descartadas
- **Desplazamiento por píxeles con pestañas cortadas en los bordes**: decisión 1.
- **Guardar la disposición calculada en la aplicación y pasársela al renderer**: el renderer conoce su ancho en columnas antes que nadie (al redimensionar); calcular lo mismo en los dos con las mismas entradas ya funciona para el clic desde H8.1.
