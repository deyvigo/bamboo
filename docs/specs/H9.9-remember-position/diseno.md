# Diseño H9.9

Enlaces: [spec](spec.md), [H9.6](../H9.6-remember-size/spec.md) (estado guardado), [arquitectura.md](../../arquitectura.md).

## Dónde se engancha
```
bamboo-app   state.rs: SavedState::position: Option<(f32, f32)>; window-x, window-y             R1
             placement.rs (nuevo): visible(position, width, screens) -> bool, sin winit          R3, R4
             app.rs: Gui::new lee el estado antes de crear la ventana; with_position y
                     with_inner_size guardados; save_state guarda outer_position                R2, R3
```

## Estado (R1)
- `SavedState` gana `position: Option<(f32, f32)>`. `parse` lee `window-x` y `window-y` con un validador nuevo, `coordinate` (finito, `|v| <= 100_000`; el `points` de H9.6 rechaza los negativos), y solo da posición si están los dos. `format` las escribe tras el tamaño.

## Visibilidad (R3, R4)
```rust
/// A screen in points, in the coordinates of the desktop.
pub struct Screen { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

/// Whether a window whose frame starts at `position`, `width` points wide, can be
/// grabbed: the strip of its tab bar overlaps a screen by at least MIN_GRAB.
pub fn visible(position: (f32, f32), width: f32, screens: &[Screen]) -> bool
```
- La franja es `[x, x + width] × [y, y + TAB_BAR_PT]`; con cada pantalla se calcula la intersección, y basta una de al menos 40 × 20 pt.
- Las pantallas salen de `ActiveEventLoop::available_monitors()`: `position()` y `size()` son píxeles de cada pantalla, que se pasan a points con su `scale_factor()`. Es lo que winit usa también para `outer_position` y `with_position` en macOS, así que las dos cosas están en las mismas coordenadas.
- Sin tamaño guardado, el ancho de la franja es el provisional (960 pt).

## Crear la ventana en su sitio (R3)
Hoy la ventana se crea con `PROVISIONAL_SIZE` y después `request_inner_size` le da el tamaño guardado o el de 80 × 24. Para que no se vea moverse:
- `state::load()` sube al principio de `Gui::new`, antes de `create_window`.
- Con tamaño guardado, los atributos llevan ya `with_inner_size(guardado)`; con una posición visible, `with_position(LogicalPosition)`. La llamada posterior a `request_inner_size` con el mismo tamaño no cambia nada.
- Tras `request_inner_size`, con una posición visible se llama a `set_outer_position` con ella otra vez: al mostrar una ventana nueva macOS la ajusta para que quepa entera en la pantalla (y la saca de un borde que pasaba un poco), mientras que mover una ventana ya visible no la ajusta.
- Sin tamaño guardado sigue como hoy (el tamaño de 80 × 24 depende de la fuente, que se carga después); si hubiera posición, también se pasa.

## Guardar (R2)
`save_state` añade `window.outer_position()` pasado a points con `scale_factor()` cuando no está a pantalla completa (y si el sistema la da); a pantalla completa, o si no la da, conserva `self.saved.position`.

## Alternativas descartadas
- **Guardar en píxeles físicos**: con pantallas de escalas distintas, la misma cifra cae en sitios distintos según la pantalla.
- **Crear la ventana invisible y mostrarla al colocarla**: con los atributos ya no hace falta, y mostrarla después cambia cuándo se pinta el primer frame.
- **Corregir la posición para meterla entera en una pantalla**: mueve ventanas que el usuario dejó a propósito sobre un borde; macOS ya ajusta lo que no admite (R5).
