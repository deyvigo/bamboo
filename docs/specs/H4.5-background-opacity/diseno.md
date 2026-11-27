# Diseño H4.5

Enlaces: [configuracion.md](../../configuracion.md), [memoria.md](../../memoria.md), [spec](spec.md), [H4.2](../H4.2-config-reload/diseno.md), [H4.4](../H4.4-config-themes/diseno.md).

## Dónde va cada cosa
```
.conf ──► bamboo-config: Config { background_opacity: f32, background_blur: u32 }
                │
                ▼
        bamboo-app: Settings { opacity, blur }   (Settings::diff → Changes { opacity, blur, … })
                │
   ┌────────────┼──────────────────────────────┐
   ▼            ▼                              ▼
Window         Renderer                       blur.rs (macOS)
with_transparent / set_transparent   set_opacity(opacity)       set_blur(window, radius)
(solo si opacity < 1)               ├─ alfa del fondo por defecto en cada instancia
                                    ├─ color de limpieza premultiplicado
                                    └─ modo de alfa de la superficie (opaco / transparente)
```

## `bamboo-config`
- `Config` gana `background_opacity: f32` (defecto `1.0`) y `background_blur: u32` (defecto `0`; `false` se guarda como `0` y `true` como `20`).
- Dos claves nuevas en `KEYS` (`background-opacity`, `background-blur`) y fuera de `PENDING`. `apply` devuelve `Invalid` fuera de rango; el mensaje lo arma `parse` con `values` (H4.3): ``expects a number from 0 to 1, found `5` ``. `show` imprime el valor para `+show-config`.
- La opacidad se lee con `f32::from_str` y se rechazan `NaN`, infinitos y valores fuera de rango. El desenfoque acepta `true`, `false` o `u32::from_str` de 0 a 100; `show` imprime `false` para 0 y el entero para el resto (`true` no se vuelve a imprimir: `20` es equivalente).

## `bamboo-render`
- **El alfa va en la instancia.** `CellInstance.bg` ya es `0xAABBGGRR` con alfa `0xff`. Las celdas con **fondo por defecto** llevan en el byte alto la opacidad (`round(opacity * 255)`); el resto, `0xff`. Así no hace falta un uniform ni una rama por celda en el shader, y las filas de una celda no cambian de tamaño.
- **Qué es «fondo por defecto».** `CellLook::new` lo sabe por el estilo: `style.bg == Color::Default` y sin vídeo inverso (el inverso toma el color de texto como fondo y es opaco, R5). Con DECSCNM el fondo por defecto es el color de texto de la configuración, y también lleva la opacidad (R4). El margen es lo que dibuja `Clear` y el color del `background` del uniform.
- **Shader.** `color` pasa a premultiplicado y se lleva un `alpha`:
  ```
  bg_alpha = frag.bg >> 24 / 255
  color = mix(unpack(bg) * bg_alpha, unpack(fg), coverage)
  alpha = mix(bg_alpha, 1.0, coverage)
  // subrayado, tachado y cursor: color = mix(color, línea, cobertura), alpha = mix(alpha, 1.0, cobertura)
  return vec4(color, alpha)
  ```
  Con `bg_alpha = 1` es exactamente lo de ahora. El pipeline sigue con `blend: None`: el fragmento ya sale final y premultiplicado.
- **Color de limpieza.** `Renderer::present` limpia con `background()` premultiplicado por la opacidad: `(r·a, g·a, b·a, a)`. El margen y las celdas vacías coinciden.
- **Modo de alfa de la superficie.** Metal solo ofrece `Opaque` y `PostMultiplied` en `wgpu`. Con opacidad 1 se pide `Opaque` (como hoy); con menos, `PostMultiplied`. `CoreAnimation` espera color premultiplicado aunque `wgpu` lo llame «post»: la salida es premultiplicada y se comprueba en la ventana real que no hay halos oscuros ni colores lavados. Si no fuese así, se ajusta el shader (ver «Riesgos»).
- **API.** `GridRenderer::set_opacity(queue, opacity)` guarda el valor, fuerza reconstruir todas las filas y reescribe el uniform; `Renderer::set_opacity(opacity)` además reconfigura la superficie cuando cruza el 1 (`alpha_mode` y `surface.configure`). No se toca el atlas: los glifos son cobertura y el color los pinta el shader.

## `bamboo-app`
- `Settings` gana `opacity` y `blur`; `Changes` gana `opacity` y `blur`, y `diff` las compara.
- **Ventana.** `Window::default_attributes().with_transparent(settings.opacity < 1.0)` al crearla; en la recarga, `window.set_transparent(opacity < 1.0)` cuando cruza el 1. `winit` pone el fondo de la ventana a `clearColor` y `setOpaque(false)`.
- **`blur.rs`** (solo macOS): `set_blur(window: &Window, radius: u32)`. Obtiene el número de ventana desde el `NSView` del `raw-window-handle` (`[view window]`, `[window windowNumber]`) y llama a `CGSSetWindowBackgroundBlurRadius(CGSMainConnectionID(), número, radio)`, declaradas en un bloque `extern "C"` con el enlace a `CoreGraphics`. Es la misma llamada que hace `winit`. Se aplica al crear la ventana y en cada cambio. Si no se consigue el número de ventana, se registra y sigue. Es el primer `unsafe` de `bamboo-app`; se acota a ese módulo, con un comentario por cada bloque.
- La recarga de `background-opacity` y `background-blur` pasa por `apply_settings` como el resto: `renderer.set_opacity`, `set_transparent` y `blur::set_blur`, y después `request_redraw`.

## La barra de título (R15)
Con `with_titlebar_transparent(true)` la barra no se dibuja: muestra el color de la ventana. `appearance::set_background` le pone a la `NSWindow` ese color, `background` con el alfa de la opacidad (`NSColor colorWithDeviceRed:green:blue:alpha:`, el espacio más parecido a como el renderer escribe los colores sin conversión). Se llama al crear la ventana y en cada cambio de colores u opacidad, siempre **después** de `set_transparent`, que pone su propio color. El contenido no cambia de sitio: la barra sigue ocupando su alto y el grid empieza debajo; solo cambia lo que se ve en ella. El desenfoque cubre toda la ventana, también la barra. `blur.rs` pasó a llamarse `appearance.rs`.

## Riesgos y cómo se miden
- **Premultiplicado.** Si `CoreAnimation` lo trata como no premultiplicado (colores lavados con transparencia), el síntoma es visible en la primera prueba en la ventana real. El arreglo es solo el shader (dividir o no por el alfa al salir).
- **Memoria.** Una superficie con composición puede retener más memoria del sistema (cf. H2.2). Se mide `footprint` con y sin transparencia antes de dar la historia por buena (R13).
- **API privada.** `CGSSetWindowBackgroundBlurRadius` no está documentada; la usan Terminal.app, `winit` y Ghostty. Si desapareciera, el síntoma sería un fallo al llamarla; por eso se aísla en `blur.rs` y no afecta a la transparencia.

## Alternativas descartadas
- **Un uniform con la opacidad y una rama por celda en el shader:** más código y una rama por píxel para saber si el fondo es el por defecto; el alfa en la instancia lo resuelve con los datos que ya hay.
- **Ventana siempre transparente:** coste de composición para todos (decisión 3).
- **Desenfoque propio en la GPU:** copiar y desenfocar el contenido de detrás no es posible (no se puede leer lo que hay bajo la ventana) y duplicaría la superficie; lo hace el sistema.
- **`NSVisualEffectView`:** cambia la jerarquía de vistas de `winit` y da el estilo del sistema, no el radio configurable.
