# Diseño H4.3

Enlaces: [configuracion.md](../../configuracion.md), [spec](spec.md), [H4.1](../H4.1-config-file/diseno.md), [H4.2](../H4.2-config-reload/diseno.md).

## `bamboo-config`
- **Qué archivo se leyó.** `read_config` devuelve hoy `(Option<Config>, Vec<Warning>)`. Pasa a devolver además la ruta que se leyó (`Option<PathBuf>`), para el `RUTA:` de `+validate-config`. El orden de búsqueda y la lectura no cambian. `load` sigue siendo lo mismo con la configuración por defecto.
- **Validar una ruta.** `parse` ya devuelve los errores de un texto; `+validate-config RUTA` lee el archivo y llama a `parse`. La lectura se inyecta, como en `load_with`, para probarlo sin disco.
- **Un solo texto para lo que acepta cada clave.** Los mensajes de valor se arman con `key.values` de la tabla (el mismo que la plantilla): `` `font-size` expects a number from 4 to 128, found `big` ``. Hoy cada `apply` escribe su propio texto; pasa a devolver solo el motivo corto y `parse` arma el mensaje con el nombre, lo que acepta y lo que se encontró. Así no puede divergir de la plantilla.
- **Sugerencias.** `suggest(name) -> Option<&'static str>`: la clave de `KEYS` con menor distancia de Levenshtein, si es ≤ 2 y menor que la mitad de `name.len()`. Solo `KEYS` (no `PENDING`): una clave documentada pendiente se ignora antes de llegar aquí.
- **Línea sin `=`.** Si contiene `:`, el mensaje añade ``use `key = value` ``.

## `bamboo-app`
- **`+validate-config`** en `commands.rs`, con el mismo estilo que `+show-config`: recibe un cargador y un lector inyectados, la salida estándar y la de errores, y devuelve el código. Sin argumentos usa `read_config`; con una ruta, el lector.
- **Título.** Función pura `window_title(warnings: &[Warning]) -> String` en `settings.rs` o en un módulo pequeño: sin errores `Bamboo`; con uno, ``Bamboo: configuration error, line N: MENSAJE`` (o sin la línea si el error es del archivo); con varios, la cuenta. `Gui` guarda el título que tiene y llama a `window.set_title` solo si el nuevo difiere. Se llama al crear la ventana (con los avisos del arranque, que `main` ya tiene) y desde `reload_config` cuando se leyó un archivo.
- **Los avisos del arranque** llegan a `Gui::new` junto a `Settings`: `main` los pasa a `App::new`. No se guardan: solo el título resultante.

## Qué no cambia
- El parser sigue sin abortar: una línea inválida se salta y el resto se aplica.
- Los avisos siguen yendo a `tracing`.

## Alternativas descartadas
- **Diálogo del sistema (`NSAlert`)**: interrumpe en cada guardado con errores y exige AppKit directo.
- **Escribir en la rejilla**: ensucia la pantalla de la shell y se mezcla con su salida.
- **Barra dibujada por el renderer**: mucho trabajo para una interfaz que se rehará con las pestañas.
- **`strsim` u otra dependencia para la distancia de edición**: son 15 líneas y una dependencia más por cada actualización.

## Lo que quedó al implementarlo
- `Warning` gana `file: Option<PathBuf>`; su `Display` da `RUTA:LÍNEA: mensaje` (o `RUTA: mensaje`) cuando hay archivo, y `line N: mensaje` sin él, como antes. `read_config` devuelve `Loaded { path, config, warnings }` y rellena `file` en los avisos de las líneas.
- `apply` devuelve `Result<(), Invalid>` y `parse` arma el mensaje con `key.values`: todos los errores de valor tienen la forma `` `clave` expects LO-QUE-ACEPTA, found `valor` ``. Antes, los de color no decían la clave.
- Los avisos del archivo entero dejan de llevar la ruta en el texto (`cannot read the file: …`, `$BAMBOO_CONFIG points to a file that does not exist`): la ruta va en `file`.
- `commands::run` recibe `Sources { load, read }` para probar `+show-config` y `+validate-config` sin disco. `+show-config` imprime ahora los avisos como `bamboo: warning: RUTA:LÍNEA: …`.
- `App` guarda los avisos del arranque solo hasta crear la ventana (`std::mem::take`); `Gui` guarda el título que tiene y llama a `set_title` solo cuando cambia.
- Comprobado con la ventana real, leyendo el título por AppleScript: un error, dos errores, corregido (vuelve a `Bamboo`), archivo borrado (no cambia) y un error nuevo.

