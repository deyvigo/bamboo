# Diseño H11.3

Enlaces: [spec](spec.md), [H9.6](../H9.6-remember-size/spec.md) (estado guardado), [H9.9](../H9.9-remember-position/diseno.md), [H10.3](../H10.3-inherit-directory/spec.md) (carpeta de una shell nueva), [H8.5](../H8.5-rename-reorder-tabs/spec.md) (nombres).

## Dónde se engancha
```
bamboo-config  window-save-state: SaveState { Always, Never }, por defecto Never                 R1
bamboo-app     session_state.rs (nuevo): SavedSession { windows, active }, parse, format,         R3, R6, R8, R9
                       load, save, remove; sin winit
               app.rs: save_state guarda o borra la sesión; Gui::new la restaura                  R3–R5, R7
```

## El archivo
```
# Written by Bamboo when it closes. Not meant to be edited.
active-window = 1
window = name=dev icon=3 active-tab=0
tab = dir=/Users/me/dev name=servidor
tab = dir=/Users/me/dev/bamboo
window = icon=5 active-tab=0
tab = dir=/Users/me/my%20notes
```
- `window` abre un espacio y los `tab` que le siguen son suyos. Cada valor es `clave=valor` separado por blancos; los valores van codificados con `%XX` (R6). `icon` es el índice en `SIDEBAR_ICON_COLORS`.
- `parse` es tolerante (R8): una línea o un campo que no entiende se salta; un `tab` antes del primer `window` se ignora; los índices activos fuera de rango pasan a 0.

## Guardar
- `save_state` (ya se llama en `exiting`) añade: con `Always` y pestañas abiertas, `SavedSession` de `self.windows` y de `self.tabs` (las del espacio que se ve están en `self.tabs`, no en su `WindowSlot`). Con `Never` o sin pestañas, `remove()`.
- La carpeta de cada pestaña sale como en `start_directory`: `OSC 7` si `is_local`, si no `pty.cwd()`; sin ninguna, `dir` se omite y al restaurar se usa `working-directory`.

## Restaurar
- `Gui::new` lee la sesión si la configuración dice `Always`, antes de crear la primera pestaña. Para cada espacio, un `WindowSlot` con su color y nombre; para cada pestaña, `Session::spawn` con su carpeta si `is_dir`, si no `directory::choose` sin heredar. Se activan el espacio y la pestaña guardados; si no quedó ninguna pestaña, el camino de hoy.
- `spawn_session` gana un parámetro con la carpeta ya elegida para no repetir `start_directory`.

## Alternativas descartadas
- **JSON o TOML**: un crate más (`serde`) para un archivo que solo escribe y lee Bamboo; el formato de líneas ya se usa en `state.conf`.
- **Guardar en `state.conf`**: lo escribe siempre H9.6 y `never` tendría que borrar solo una parte.
