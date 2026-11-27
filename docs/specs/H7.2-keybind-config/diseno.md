# Diseño H7.2

Enlaces: [spec](spec.md), [H7.1](../H7.1-default-keybinds/diseno.md), [H4.1](../H4.1-config-file/spec.md), [H4.2](../H4.2-config-reload/spec.md), [atajos.md](../../atajos.md), [configuracion.md](../../configuracion.md).

## Dónde se engancha
```
bamboo-input  parse_keybind(&str) -> Result<Parsed, KeybindError>          R1 a R5, R10
              Parsed { Clear, Directive(Directive), Ignored }
            Directive { Bind(Trigger, Action), Unbind(Trigger) }
            Display para Trigger y Action (forma canónica)               R5
            Keybinds::with_directives(base, &[Directive|Clear])          R6 a R9
bamboo-config Config.keybinds: Vec<Entry>   (Entry = Clear | Directive)    R6, R8
            clave `keybind` en KEYS (apply, reset, show, template)       R14
            Loader: conflictos (R11) con el archivo y la línea           R10, R11
bamboo-app    Settings.keybinds: Arc<Keybinds> = defaults + Config.keybinds
            Changes.keybinds; Gui lee settings.keybinds                  R12
```

## `bamboo-input`
- **Analizar.** `parse_keybind(value)` parte en el primer `=`; sin `=` solo vale `clear`. El atajo se parte en `+` y la última pieza es la tecla (el resto, modificadores). Una tecla vacía (`cmd+`) o un `+` suelto es un error. Las piezas se pasan a minúsculas. La tabla de nombres de tecla (`plus`, `comma`, `pageup`…) es una `const` de pares nombre/`BindKey` que sirve a la vez para analizar y para escribir la forma canónica, así el ida y vuelta de R5 no puede divergir.
- **La acción.** Se parte en el primer `:`. Los nombres conocidos salen de una tabla `ACTIONS` (nombre, argumento permitido) y la misma tabla alimenta la sugerencia («did you mean») con la distancia de edición que ya usa `bamboo-config` (`distance`; se mueve a `bamboo-input` si hace falta o se duplica en una función de 15 líneas: se decide al implementar). Las acciones futuras viven en `IGNORED_ACTIONS`; `send_text` tiene su error propio.
- **Errores.** `KeybindError` es un enum con `Display` en inglés (`UnknownKey(String)`, `UnknownModifier`, `DuplicateModifier`, `UnknownAction{name, suggestion}`, `UnexpectedArgument`, `NotAvailableYet(&'static str)`, `Expected`). `bamboo-config` lo pone en el aviso tal cual.
- **Aplicar.** `with_directives(base, entries)` recorre en orden: `Clear` vacía el mapa, `Bind` inserta y `Unbind` quita. Sustituye a `with_user` de H7.1 (sus tests se migran).

## `bamboo-config`
- **Clave `keybind`.** `Config.keybinds: Vec<KeybindEntry>` con `KeybindEntry::{Clear, Directive}`. `apply` analiza y empuja; `Parsed::Ignored` no empuja nada y devuelve `Ok`; un error devuelve `Invalid`. `reset` vacía la lista. `show` escribe `clear` o `atajo=acción` con la forma canónica.
- **Mensaje de error.** El `apply` de `keybind` analiza y empuja la entrada; ante un error devuelve `Invalid`. El `Loader`, que ya compone el aviso genérico («`keybind` expects …, found …»), para esta clave vuelve a analizar el valor y usa el `KeybindError` como mensaje (`keybind`: unknown key `foo` in `cmd+foo=copy`). Es un `if name == "keybind"` en un solo sitio y evita añadir un campo de detalle a las 40 claves.
- **Conflictos.** El `Loader` guarda un `HashMap<Trigger, (Option<PathBuf>, usize, Action)>` de lo visto desde el último `clear` y avisa cuando llega otra acción distinta para la misma combinación. Como `Loader` ya sigue los `include`, el recuento cruza archivos. La recarga crea un `Loader` nuevo, así que no queda estado entre recargas.
- **Plantilla y `+show-config`.** `keybind` es una entrada normal de `KEYS` (`file_level: false`): `show` da las líneas y `template` un ejemplo comentado (`# keybind = cmd+k=unbind`).

## `bamboo-app`
- `Settings::from_config` construye `Arc::new(Keybinds::with_directives(Keybinds::defaults(Platform::current()), &entries))`. `Settings` ya deriva `PartialEq`, y `Keybinds` también, así que `diff` compara por valor y `Changes.keybinds` solo se activa si la tabla cambia. `apply_settings` no tiene que hacer nada con ella más que guardar `self.settings = new`.
- `Gui` pierde su campo `keybinds` (H7.1) y `handle_key` lee `self.settings.keybinds`.
- La recarga reconstruye la tabla (≈ 35 entradas) solo cuando el archivo cambia; la anterior se libera al soltar el último `Arc`.

## Alternativas descartadas
- **Guardar el texto de `keybind` y analizarlo en `bamboo-app`:** pierde la línea del archivo en los avisos y obliga a duplicar la gramática en `+show-config`.
- **Un `detail` en el `Invalid` de todas las claves:** toca 40 claves por una sola que lo necesita.
- **Que `unbind` solo valga para atajos de por defecto:** `unbind` de un atajo del usuario anterior es útil con `include` (un archivo base y otro que quita cosas).
