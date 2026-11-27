# Diseño H4.2

Enlaces: [arquitectura.md](../../arquitectura.md), [configuracion.md](../../configuracion.md), [memoria.md](../../memoria.md), [spec](spec.md).

## Flujo
```
guardar bamboo.conf
   │
   ▼
callback de notify (hilo de FSEvents)  ──►  UserEvent::ConfigChanged
   SIGUSR2 (signal-hook)  ───────────────►  UserEvent::ConfigChanged (sin espera)
                                                              │
                       bucle de eventos: agrupa 50 ms (WaitUntil)
                                                              │
                                                              ▼
                                   bucle de eventos: bamboo_config::load()
                                                              │
                                              Settings nuevos ≠ actuales
                                                              │
        ┌─────────────┬──────────────┬─────────────┬──────────┴───────────┐
        ▼             ▼              ▼             ▼                      ▼
     colores       padding       font-size       cursor              (sin cambios:
   (renderer +   (renderer +   (fuente + atlas  (Terminal)             no se hace nada)
    Terminal)     grid + PTY)   + grid + PTY)
```

## `bamboo-config`
- `candidate_paths(env) -> Vec<PathBuf>` expone las tres ubicaciones de `load_with` (hoy privadas en `candidates`), para que la aplicación sepa qué vigilar. La búsqueda sigue siendo `load()`.
- La tabla de claves gana el campo `reload: Reload { Live, Restart }`; las nueve claves aplicadas son `Live`. La plantilla de `--default` lo muestra por clave. Ninguna es `Restart` hoy (decisión 5).

## `bamboo-app`
- Módulo `watcher.rs`:
  - **Agrupador** (`Debounce`), sin dependencia de `notify` ni del reloj: recibe `event(now)` y devuelve el plazo hasta el que hay que esperar; `due(now)` dice si ya hay que recargar. Vive en `Gui` y el bucle lo consulta en `about_to_wait` para elegir `WaitUntil` o `Wait`, como `blink.rs` con el parpadeo. Se prueba con instantes sintéticos.
  - **Vigilante**: crea el `notify::RecommendedWatcher` sobre los directorios que existan; su callback filtra por nombre de archivo y llama a `EventLoopProxy::send_event(UserEvent::ConfigChanged)`, con la bandera de "ya hay uno pendiente" como `Output`. No hay hilo propio de Bamboo.
  - **Señal**: `signal-hook` registra `SIGUSR2`; su hilo, bloqueado, envía el mismo evento marcado como inmediato (se recarga sin esperar los 50 ms).
- `Gui` guarda los `Settings` actuales. `reload_config()`:
  1. `bamboo_config::load()`; si no encontró ningún archivo (ni había aviso de lectura), se conserva lo que hay (R5).
  2. `Settings::from_config`, y `Settings::diff(&old, &new) -> Changes` con banderas (`colors`, `padding`, `font_size`, `cursor`). Vacío ⇒ no se hace nada.
  3. Aplica en este orden: fuente (si cambió), colores, padding, cursor; después `update_grid` una sola vez, `update_min_window_size` y `request_redraw`.
- La aplicación del cursor (R11): `Terminal::set_default_cursor_style` pasa a cambiar el estilo actual solo si coincidía con el anterior valor por defecto. Se necesita ese anterior valor, que `Terminal` ya guarda como `default_cursor_style`.

## `bamboo-render`
- `GridRenderer` gana:
  - `set_colors(queue, background, foreground, cursor, palette)`: guarda los colores, `force_all = true`, reescribe el uniform (que lleva el cursor y el fondo). No toca el atlas.
  - `set_padding_pt(queue, padding_pt)`: recalcula `padding` con la escala actual, `force_all = true` y reescribe el uniform.
  - `set_font_size(device, queue, size_pt)`: el cuerpo de `set_scale_factor` sin el cambio de escala (fuente, atlas, bind group, `force_all`, uniform). `set_scale_factor` pasa a usarlo.
  - `atlas_resets()`: contador de reinicios del atlas, para los tests.
- `Renderer` los reexporta con los mismos nombres. La limpieza de pantalla (`Clear`) ya sale de `grid.background()` desde H3.3.
- `GridSettings` sigue siendo la fuente de verdad del renderer: los métodos nuevos actualizan sus campos.

## Qué no cambia
- La ventana no se redimensiona (R10): `update_grid` recalcula filas y columnas con el tamaño actual.
- `Terminal::resize` y el aviso a la shell ya existen (H1.3); se reutilizan.

## Alternativas descartadas
- **Sondeo de la fecha del archivo**: decisión 1.
- **Vigilar solo el archivo**: se pierde con el guardado atómico (el archivo vigilado deja de existir), decisión 2.
- **Reconstruir el renderer entero al recargar**: regenera el atlas y vuelve a crear los recursos de la GPU aunque solo cambie un color; incumple el criterio de la historia.
- **Aplicar todo a ciegas sin comparar**: sin `Changes` cada guardado, aunque no cambie nada, redibujaría y reiniciaría el atlas.

## Lo que quedó al implementarlo
- `bamboo-config`: `candidate_paths()` y `read_config()` (devuelve `None` si no se leyó ningún archivo; `load()` es lo mismo con la configuración por defecto). La tabla de claves tiene `reload: Reload { Live, Restart }`; `Restart` no lo usa ninguna clave todavía.
- `bamboo-app`: `UserEvent::ConfigChanged` (agrupado) y `UserEvent::ReloadConfig` (la señal, sin espera). `Settings::diff` da `Changes { colors, padding, font_size, cursor_style }`.
- `bamboo-render`: `set_colors`, `set_padding_pt` y `set_font_size`; `set_scale_factor` y `set_font_size` comparten `rebuild_font`. En las pruebas, el arnés limpia el fondo con `grid.background()`, como la aplicación.
- `bamboo-term`: `set_default_cursor_style` mueve el estilo actual solo si coincidía con el anterior por defecto.
- **Medido** (R13, `release` y registro con marca de tiempo, 8 guardados atómicos): de 62 a 64 ms desde que se guarda hasta que se aplica. Con el frame, unos 80 ms, frente a los 200 ms del plazo.

