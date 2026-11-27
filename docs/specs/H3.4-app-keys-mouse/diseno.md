# Diseño H3.4

Enlaces: [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md), [spec](spec.md).

## Reparto
```
winit ──► bamboo-app ──► bamboo-input ──► bytes ──► PTY
              ▲              ▲
              └── InputModes ┴── Terminal (bamboo-term)
```
- `bamboo-term` no sabe nada de teclas ni de ratón: solo guarda `InputModes` y lo expone con `input_modes()`, una copia pequeña (`Copy`).
- `bamboo-input` recibe los modos como argumento (`encode(key, mods, modes)`) y no depende de `bamboo-term`: define sus propios tipos `KeyModes` y `MouseMode`/`MouseFormat`, y la aplicación convierte. Así el crate sigue sin dependencias de pantalla.
- `bamboo-app` toma el cerrojo del terminal un instante para copiar los modos al procesar cada evento, igual que ya hace con `cursor_visible`.

## `bamboo-term`
- Campos nuevos: `cursor_keys: bool`, `keypad: bool`, `focus_reporting: bool`, `alternate_scroll: bool` (inicial `true`), `mouse_level: MouseLevel { None, Click, Drag, Motion }`, `mouse_format: MouseFormat { Normal, Sgr }`.
- `set_private_mode` añade `1`, `1000`, `1002`, `1003`, `1004`, `1006` y `1007`. Para los niveles: `h` fija el nivel; `l` lo pone a `None` solo si coincide con el activo.
- `ESC =` y `ESC >` se añaden al despachador de `ESC` sin intermedios.
- `ESC c` ya reinicia el terminal: se añade el reinicio de los modos junto al de DECOM.

## `bamboo-input`
- `Key` gana `Home`, `End`, `Insert`, `Delete`, `PageUp`, `PageDown`, `Function(u8)` y `Keypad(KeypadKey)`.
- `KeypadKey` cubre `Digit(u8)`, `Enter`, `Multiply`, `Add`, `Comma`, `Subtract`, `Decimal` y `Divide`. En la aplicación se reconoce con `KeyEvent::location == KeyLocation::Numpad`; sin DECKPAM se codifica como el texto normal.
- `encode_mouse(event, level, format) -> Option<Vec<u8>>` con un `Vec` pequeño por evento; el ratón no es una ruta caliente (decenas de eventos por segundo).

## `bamboo-app`
- La lógica que no es de winit (acumular la rueda, deduplicar el movimiento por celda, decidir si la rueda va como ratón, como flechas o a ninguna parte) va a un módulo `pointer.rs` con tests, como `blink.rs` para el parpadeo.
- La posición del puntero se pasa a celdas con el mismo `padding` y `cell_metrics` que usa `grid_dimensions`.
- El foco ya llega en `set_focused`; se añade ahí el `ESC [ I` / `ESC [ O`.

## Alternativas descartadas
- **Codificar el ratón dentro de `Terminal`**: lo acopla a la ventana y obliga a que `Terminal` conozca las celdas del puntero.
- **Un `enum` único de modos de ratón con el formato incluido**: el formato es ortogonal al nivel y las aplicaciones activan uno sin tocar el otro.
- **Tomar el cerrojo del terminal una vez por evento de ratón para todo**: se toma una vez para copiar los modos; el resto se hace fuera del cerrojo.
