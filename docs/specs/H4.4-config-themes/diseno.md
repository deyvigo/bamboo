# Diseño H4.4

Enlaces: [configuracion.md](../../configuracion.md), [spec](spec.md), [H4.1](../H4.1-config-file/diseno.md), [H4.2](../H4.2-config-reload/diseno.md), [H4.3](../H4.3-config-errors/diseno.md).

## Dónde vive cada cosa
Todo el trabajo de leer archivos está en `bamboo-config`: `Config` no cambia, y `bamboo-app` solo recibe de más la lista de archivos que se leyeron.

```
read_config_with(env, read)
   │  busca el archivo principal (H4.1)
   ▼
Loader { env, read, stack, files }        stack: archivos que se están leyendo (ciclos)
   │                                       files: todo lo leído, para vigilarlo
   ├── load_file(path)                     lee el texto, lo recorre línea a línea
   │      ├── theme  → aplicado ANTES de las demás líneas del archivo (R8)
   │      ├── include → load_file(ruta resuelta) en su sitio
   │      └── otras claves → key.apply (como hoy)
   ▼
Loaded { path, config, warnings, files }
```

## `bamboo-config`
- **`parse(text)`** sigue existiendo para los tests y las llamadas sin sistema de archivos. Su comportamiento con `include` y `theme` no cambia: se ignoran sin aviso, como hoy. Los incluidos pasan por el cargador nuevo.
- **Cargador (`Loader`)** con la lectura y el entorno inyectados, como `read_config_with`. Recorre un archivo en dos pasadas por sus líneas: primero busca `theme` (la última) y lo aplica; después recorre el resto en orden. Eso da la regla de R8 sin guardar el archivo dos veces: se lee a una `String` y se itera dos veces.
- **Resolución de rutas** (`resolve(base_dir, value, home)`): `~/` → `$HOME`, absoluta tal cual, relativa → `base_dir.join(value)`. El `base_dir` es el directorio del archivo que contiene la línea; para el principal, el de su ruta. La ruta se normaliza léxicamente (quita `.` y `..` sin tocar el disco) para comparar en el ciclo.
- **Ciclos:** `stack: Vec<PathBuf>`. Si la ruta resuelta ya está en la pila, el aviso lleva la cadena `a -> b -> a`. Profundidad máxima 10 y 64 archivos en total, con el mismo aviso.
- **Temas:** `themes.rs` con `const THEMES: &[(&str, &str)]` y `include_str!("../themes/dracula.conf")` etc. Cada archivo es un `.conf` normal. `tokyo-night.conf` repite los valores por defecto y un test comprueba que dan `Config::default()`. Un nombre desconocido usa la misma `suggest` de H4.3, ahora sobre una lista de nombres cualquiera.
- **Regla nombre/ruta:** `is_path(value) = value.contains('/') || value.starts_with('~') || value.ends_with(".conf")`.
- **Un tema no puede elegir otro:** el cargador sabe si está leyendo un tema; en ese caso la línea `theme` da el aviso de R10.
- **Avisos:** cada aviso lleva `file` y `line` del archivo donde pasó (H4.3). Los de un `include` fallido van en la línea del `include`, con el archivo que lo contiene.
- **La tabla de claves** gana `theme` e `include` (descripción, valores, plantilla) para la plantilla de `--default`. No se aplican con `apply`, las trata el cargador; salen de `PENDING`. `effective` no las imprime.
- **`Loaded.files: Vec<PathBuf>`**: el principal, los incluidos y los temas por ruta, en el orden en que se leyeron, **incluidos los que no se pudieron leer** (un `include` que falta se empieza a vigilar por si aparece).

## `bamboo-app`
- **Vigilante.** `ConfigWatcher` guarda el `RecommendedWatcher`, los directorios que vigila y los nombres de archivo que le interesan (en un `Arc<Mutex<_>>` que comparte con el *callback*). `retarget(&mut self, files: &[PathBuf])` calcula los directorios y nombres nuevos, hace `watch` de los directorios que faltan, `unwatch` de los que sobran y cambia los nombres. Se llama desde `reload_config` con `loaded.files` (y al arrancar, con los de la primera lectura).
- **Primera lectura.** `main` hoy llama a `bamboo_config::load`; pasa a `read_config` para tener `files` y los entrega a `Gui::new` junto a los avisos. Antes de leer nada, los candidatos de H4.2 siguen siendo lo que se vigila si no hay archivo.
- **Título.** `window_title` recibe también el archivo principal: si el aviso (en el caso de un solo error) tiene un `file` distinto, muestra `nombre:línea` con el nombre base del archivo.
- **`+validate-config` y `+show-config`** usan `read_config_with` y el lector inyectado: los includes salen gratis. Con `RUTA`, el cargador arranca en ese archivo.

## Qué no cambia
- `Config`, `Settings`, el renderer y `Terminal`.
- El orden de búsqueda del archivo principal.
- Que una línea inválida se salta y el resto se aplica.

## Alternativas descartadas
- **`theme` como un `include` en su posición**: un `background` anterior se perdería sin aviso (decisión 1).
- **Buscar el nombre como archivo y luego como tema**: un archivo `dracula` suelto cambiaría el tema sin querer (decisión 2).
- **Temas como archivos instalados junto al binario**: el binario es un solo archivo y `.app` en el incremento 12; el texto incrustado no depende de una ruta.
- **Una dependencia para canonicalizar rutas o para el árbol de includes**: el recorrido es de unas decenas de líneas y la normalización léxica basta; los enlaces simbólicos los cubre el límite de profundidad.
- **Vigilar siempre todo el directorio de configuración**: reaccionaría a cualquier archivo ajeno; vigilar solo los directorios de los archivos leídos mantiene el filtro por nombre de H4.2.

## Lo que quedó al implementarlo
- `bamboo-config`: `loader.rs` (el cargador, `resolve`, `normalize`), `themes.rs` (los cuatro temas con `include_str!` desde `crates/bamboo-config/themes/*.conf` y la regla nombre/ruta). `parse(text)` usa el mismo cargador sin sistema de archivos, así que ignora `include` y `theme` como antes. `load_path_with(ruta, env, read)` lee un archivo cualquiera con sus includes (lo usa `+validate-config RUTA`). `Loaded.files` lleva todos los archivos pedidos.
- Los temas fijan cursor, fondo, texto y 16 colores. `tokyo-night` repite el aspecto por defecto, con el cursor del color del texto escrito explícitamente, no «sin definir»; la configuración que resulta tiene el mismo aspecto pero no es `==` a `Config::default()` (`cursor_color` es `Some`). Un test lo comprueba por aspecto.
- `theme` e `include` están en la tabla de claves solo para la plantilla (`file_level`); `effective` no los imprime.
- `bamboo-app`: `ConfigWatcher` guarda el vigilante, sus directorios y los nombres (compartidos con el *callback* tras un `Mutex`); `retarget` se llama tras cada lectura con los candidatos y `Loaded.files`. `window_title` recibe el archivo principal (el primero de `files`). `commands::Sources` gana `env`.
- **Medido:** `footprint` en `release` con un tema y tres `include`: 32,4, 32,5 y 32,5 MB (antes 32,2–32,9); el binario crece 33 KB (4,36 → 4,39 MB).
- Comprobado con la ventana real y el título leído por AppleScript: editar un archivo incluido recarga; un error en él da `extra.conf:2: …` en el título; cambiar de tema se aplica; quitar un `include` deja de vigilar su archivo (editarlo ya no recarga) y volver a ponerlo lo vigila.

