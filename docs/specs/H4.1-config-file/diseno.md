# Diseño H4.1

Enlaces: [arquitectura.md](../../arquitectura.md), [configuracion.md](../../configuracion.md), [memoria.md](../../memoria.md), [spec](spec.md).

## Reparto
```
bamboo.conf ─► bamboo-config ─► Config ─► bamboo-app ─► GridSettings / Terminal
              (parser,                 (convierte)    (renderer y terminal)
              defectos,
              ubicación)
```
- `bamboo-config` no depende de ningún otro crate de Bamboo. Define su propio `Color { r, g, b }` y devuelve `Config` y una lista de avisos (`Warning { line, message }`). Quien lo usa decide qué hacer con los avisos (en la aplicación, `tracing::warn!`).
- `bamboo-app` convierte `Config` a `Rgb`, a `GridSettings` y al estilo de cursor, y llama a `Terminal`. Es el único que conoce los dos lados.
- La configuración se lee antes de crear la ventana: el tamaño de la ventana inicial depende de la fuente (`initial_window_size`) y esta del tamaño configurado.

## `bamboo-config`
- **Tabla de claves** (`KEYS`): para cada clave, su nombre, tipo, valor por defecto, descripción y una función que lo aplica a `Config`. Con una sola tabla, el parser, la plantilla de `--default` y `+show-config` no se desincronizan. Las claves documentadas sin aplicar (`shell`, `font-weight`…) están en una lista aparte (`PENDING`) y se ignoran sin aviso (R6).
- `Config` guarda `font_size: f32`, `font_family: Vec<String>`, `background`, `foreground`, `cursor_color: Option<Color>` (el valor de `foreground` si es `None`), `palette: [Color; 256]`, `padding: (f32, f32)`, `cursor_style: CursorShape` y `cursor_blink: bool`.
- `Config::from_str(text) -> (Config, Vec<Warning>)` y `Config::load(env) -> (Config, Vec<Warning>)`. `env` es una función `Fn(&str) -> Option<String>` para poder probar la ubicación sin tocar el entorno del proceso de los tests.
- La paleta por defecto: 16 colores ANSI (tabla de hoy), cubo 6×6×6 con los niveles `0, 95, 135, 175, 215, 255` y grises `8 + 10·n`, calculada una vez al construir `Config::default()`.
- Parser: se recorre línea a línea; cada línea se parte en la primera `=`; los comentarios se quitan con la regla de R4 antes de partir. `palette` parte el valor en la primera `=` de nuevo.

## `bamboo-render`
- `palette.rs` deja de tener la tabla `ANSI`: `resolve` y los accesos reciben una `&Palette` (una tabla `[Rgb; 256]`). `GridSettings` gana `palette: Palette`. Las funciones que hoy llaman a `palette::indexed(n)` en los tests pasan a `Palette::default().get(n)`, con la tabla de hoy, para que los tests existentes no cambien de significado.
- La paleta se copia al renderer una vez, en `Renderer::new`.

## `bamboo-term`
- `Terminal::set_default_cursor_style(CursorStyle)` fija el estilo al que vuelven `ESC c` y `CSI 0 SP q`, y el actual si aún no se ha cambiado. `CursorStyle::DEFAULT` sigue siendo el valor de partida; cambia el campo que lo guarda en `Terminal`, no la constante.

## `bamboo-app`
- `main.rs` mira los argumentos antes de crear el bucle de eventos: si el primero empieza por `+` ejecuta el comando (`commands.rs`) y sale. Sin argumentos, carga la configuración, registra los avisos y arranca.
- Las constantes `FONT_SIZE_PT`, `PADDING_PT`, `BACKGROUND`, `FOREGROUND` y `CURSOR` salen de `app.rs` y pasan a venir de `Config`.

## Alternativas descartadas
- **Un crate de configuración con los tipos del renderer** (`Rgb`): acoplaría `bamboo-config` al renderer y a la GPU; con un `Color` propio la conversión cuesta tres líneas.
- **Un parser por clave sin tabla**: es más corto al principio, pero la plantilla de `--default` y `+show-config` acabarían divergiendo de lo que se acepta de verdad.
- **Dejar la paleta en el renderer y pasar solo las entradas cambiadas**: obliga a dos fuentes de verdad (la tabla por defecto y las cambiadas) y a una búsqueda por cada color.
