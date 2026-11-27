# Diseño H2.3

## Dónde vive cada cosa
| Pieza | Dónde | Por qué |
|---|---|---|
| `OptionAsMeta` (`None`, `Left`, `Right`, `Both`) y `acts_as_meta(left, right)` | `bamboo-input` | Es lógica pura y se prueba sin ventana. |
| `Modifiers::meta` | `bamboo-input` | `alt` ya significa "`option` pulsado" y mueve por palabras con las flechas aunque el ajuste esté desactivado; `meta` significa "envía `ESC` delante del texto". |
| Qué `option` están pulsados | `bamboo-app` | Winit lo da en `ModifiersChanged` (`lalt_state`, `ralt_state`). |
| Que la ventana no componga el `option` Meta | `bamboo-app` | `Window::set_option_as_alt` (extensión de macOS de winit). |

## Flujo
1. Al crear la ventana, la aplicación pasa a winit `OptionAsAlt::{None, OnlyLeft, OnlyRight, Both}` según el ajuste. Con un `option` Meta pulsado winit entrega el texto sin componer en `event.text` (por dentro sustituye el evento ignorando los caracteres de `option`); sin Meta lo compone como siempre.
2. En cada tecla, la aplicación calcula `meta = ajuste.acts_as_meta(izquierdo_pulsado, derecho_pulsado)` y lo pone en `Modifiers`.
3. `encode_text` antepone `ESC` al resultado cuando `mods.meta`, tanto al texto normal como al código de control (`ctrl+option+b` → `ESC 0x02`).

## Alternativas descartadas
- **Anteponer `ESC` sin pedir a winit que no componga**: `option+b` llegaría ya compuesto (`∫`) y habría que reconstruir la tecla física con `key_without_modifiers`, que depende de la distribución del teclado.
- **Reutilizar `Modifiers::alt` como Meta**: con el ajuste en `false`, las flechas y `Backspace` con `option` dejarían de mover por palabras, y hoy lo hacen.
