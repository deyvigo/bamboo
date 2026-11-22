# Interfaz

## Disposición por defecto

Con `sidebar-position = left`:

```
┌─────────────┬──────────────────────────────────────────────────────┐
│  VENTANAS   │ [ zsh ~/dev ] [ nvim main.rs ] [ cargo run ]  [+]    │
│ ● dev       ├──────────────────────────────────────────────────────┤
│   uTrr      │                                                      │
│   servidor  │   área de terminal de la pestaña activa              │
│   logs      │                                                      │
│ [+ nueva]   │                                                      │
└─────────────┴──────────────────────────────────────────────────────┘
```

Con `sidebar-position = right` la disposición se dibuja en espejo. Con la barra oculta, pestañas y terminal ocupan todo el ancho.

## Barra de pestañas

- Altura configurable (`tab-bar-height`).
- Cada pestaña muestra un título (OSC 0/2, o proceso + directorio según `tab-title-format`), un indicador de actividad y un botón de cerrar según `tab-show-close-button`.
- Botón `+` para nueva pestaña.
- Arrastrar para reordenar; doble clic para renombrar.
- Con muchas pestañas se comprimen y después hacen scroll horizontal.

## Barra lateral de ventanas

Cada entrada es una **ventana** (espacio de trabajo) que agrupa sus propias pestañas. Cambiar de entrada cambia el conjunto de pestañas mostrado arriba.

- **Posición**: izquierda por defecto. Se cambia con `sidebar-position = left|right` o en caliente con la acción `move_sidebar`.
- **Desplegable con atajo**: `toggle_sidebar` (por defecto `cmd+shift+b`, redefinible). También con botón o arrastrando el borde.
- **Contenido de cada entrada**: nombre, directorio actual y estado (actividad, comando en ejecución, código de salida del último comando).
- **Ancho**: `sidebar-width`; redimensionable arrastrando el borde y recordado entre sesiones.
- **Animación**: `sidebar-animation` (`0` la desactiva). El terminal se redimensiona **una sola vez** al terminar la animación; no hay reflow por frame.
- **Foco**: al mostrar u ocultar la barra, el foco de teclado permanece en el terminal.
- **Asomar**: `peek_sidebar` mantenido pulsado muestra la barra superpuesta sin redimensionar el terminal; desaparece al soltar o al elegir una ventana.
- **Gestión**: crear, renombrar, reordenar y cerrar ventanas con botón `+`, menú contextual y atajos (`new_workspace`, `next_workspace`, `previous_workspace`, `goto_workspace:N`).

## Estado persistente

Con `window-save-state = always`, al reabrir uTrr se restauran ventanas, pestañas, directorios, visibilidad, lado y ancho de la barra lateral.
