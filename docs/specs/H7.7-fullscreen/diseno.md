# Diseño H7.7

Enlaces: [spec](spec.md), [H0.2](../H0.2-native-window/diseno.md#pantalla-completa), [H7.1](../H7.1-default-keybinds/diseno.md), [H7.5](../H7.5-keybind-introspection/diseno.md), [atajos.md](../../atajos.md).

## Dónde se engancha
```
bamboo-input  Action::ToggleFullscreen                                       R1
            ACTIONS: ("toggle_fullscreen", …, "Enters or leaves full screen"), fuera de LATER_ACTIONS   R1
            Keybinds::defaults: (cmd+ctrl+f, Some(f11), ToggleFullscreen)  R2
bamboo-app    Gui::apply_action: toggle_fullscreen()                         R4
            appearance::pin_frames_to_top_left (al crear la ventana)       R9
```

## `bamboo-input`
- La fila de por defecto usa el segundo campo (el atajo de Linux explícito) que ya existe para `open_config`: `(Trigger::new(Char('f'), CMD | CTRL), Some(Trigger::new(Function(11), NONE)), ToggleFullscreen)`.
- `main_screen_only` no cambia (la acción no está en su lista).
- El rango de `ACTIONS` (H7.5) la coloca entre `reset_font_size` y `open_config`.

## `bamboo-app`
- `apply_action` añade `Action::ToggleFullscreen => self.toggle_fullscreen()`:
  ```rust
  let next = match self.window.fullscreen() {
      Some(_) => None,
      None => Some(Fullscreen::Borderless(None)),
  };
  self.window.set_fullscreen(next);
  ```
- En macOS, winit traduce `Borderless` a `toggleFullScreen:` de AppKit (nativa), y `fullscreen()` sigue el estado que le comunica el delegado de la ventana (`windowDidEnterFullScreen`/`windowDidExitFullScreen`), así que el botón verde y el atajo comparten estado. En Linux (X11 y Wayland), `Borderless(None)` es la pantalla completa del gestor de ventanas en el monitor actual.
- El `Resized` posterior ya lo procesa `resize` (rejilla, reflow, PTY). La tecla del atajo se consume en `handle_key` como cualquier acción.

## Texto estirado al cambiar de tamaño (R9)
Encontrado en la comprobación manual: al entrar en pantalla completa la letra se veía mucho más grande un momento y luego volvía a su tamaño. La causa no es la animación del sistema: wgpu dibuja en un `CAMetalLayer` que `raw-window-metal` añade bajo la capa de la vista con la gravedad por defecto, `kCAGravityResize`. Cuando la ventana crece de golpe, la capa crece con ella y **estira el último fotograma** (el del tamaño viejo) hasta que llega uno del tamaño nuevo.

- `appearance::pin_frames_to_top_left` busca el `CAMetalLayer` (la capa de la vista o una de sus subcapas) y le pone `contentsGravity` = `topLeft`, o `bottomLeft` si `contentsAreFlipped` (los nombres de la gravedad suponen contenido sin voltear). Se llama una vez, después de crear el `Renderer`, que es cuando existe la capa. Si no la encuentra, avisa en el log y todo sigue igual que antes.
- Lo que el fotograma viejo no cubre muestra el color de la ventana, que `set_background` ya pone al fondo del terminal, así que no hay un borde de otro color.
- `raw-window-metal` documenta que tocar la gravedad es decisión de quien crea la ventana, no de la biblioteca: aquí la ventana es nuestra.
- **No se toca** el fundido que hace macOS al entrar y salir de la pantalla completa nativa: es del sistema (lo hacen todas las aplicaciones) y solo se evita con la pantalla completa simple, que quedó fuera (decisión 1).

## Alternativas descartadas
- **`Fullscreen::Exclusive`**: cambia el modo de vídeo del monitor; es para juegos.
- **`WindowExtMacOS::set_simple_fullscreen`**: ver la decisión 1 de la spec.
- **Guardar un `bool` en `Gui`**: se desincroniza con el botón verde y con el gesto del sistema (decisión 3).
