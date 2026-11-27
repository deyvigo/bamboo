# Diseño H9.6

Enlaces: [spec](spec.md), [H9.2](../H9.2-sidebar-collapse/diseno.md) (el ancho animado).

## Dónde se engancha
```
bamboo-ui    SidebarWidth::restored(min, max, width, folded); expanded()           R6, R8
bamboo-app   state.rs: SavedState { window, sidebar_width, sidebar_folded },        R1 a R3
             state_path_with(env), parse, format, load, save (atómico)
             Gui::new: tamaño inicial y SidebarWidth desde el estado              R7, R8
             Gui::save_state; App::exiting lo llama                               R4 a R6
```

## `state.rs`
- `state_path_with(env)`: `$XDG_STATE_HOME/bamboo/state.conf`, o `$HOME/.local/state/bamboo/state.conf`; `None` sin ninguna de las dos. `state_path()` con el entorno real, como `candidates` en `bamboo-config/src/load.rs`.
- `parse(text) -> SavedState`: cada línea `clave = valor` (blancos y `#` como en la configuración); `window-width`/`window-height` cuentan solo si están las dos. Lo que no vale se ignora con un `tracing::debug!`.
- `format(&SavedState) -> String`: solo las claves que tienen valor, con una línea de cabecera que dice que el archivo lo escribe Bamboo.
- `save(path, &SavedState)`: `create_dir_all`, escribe `state.conf.tmp` y lo renombra.
- `load()` lee el archivo si existe; sin archivo o sin ruta, `SavedState::default()`.

## `SidebarWidth`
- `restored(min, max, width, folded)`: `expanded = width` acotado (si queda en el mínimo, el máximo); replegada empieza en `min`, desplegada en `expanded`.
- `expanded()` devuelve el ancho al que vuelve `toggle_sidebar`: es lo que se guarda, con `folded()`.

## `Gui`
- `Gui::new` recibe el `SavedState`. Con tamaño guardado, la ventana se pide de `LogicalSize(width, height)` en vez de `initial_window_size`; el ancho de la barra al arrancar sale de `SidebarWidth::restored` (en píxeles para `grid_dimensions`, en points para `renderer.set_sidebar`).
- `save_state()`: el tamaño de `window.inner_size()` en points si `window.fullscreen()` es `None` (si no, el del estado cargado), `sidebar.expanded()` y `sidebar.folded()`; llama a `state::save` y anota un error en el registro.
- `App::exiting` (de `ApplicationHandler`) llama a `save_state()`: es el único sitio por el que pasan todos los caminos de salida.

## Alternativas descartadas
- **`~/Library/Application Support/Bamboo`**: la configuración ya sigue las rutas XDG en macOS; el estado va a su lado.
- **Guardarlo en `bamboo.conf`**: mezclaría lo que escribe el usuario con lo que escribe la app y dispararía la recarga.
- **Guardar en cada cambio de tamaño**: más escrituras sin ganar nada salvo ante un cierre forzado.
