# Diseño H1.2

## Dependencias
| Crate | Dónde | Notas |
|---|---|---|
| `vte` 0.15 | `bamboo-term` | Máquina de estados ANSI/VT, según [arquitectura.md](../../arquitectura.md#stack). El `Parser` vive en el hilo lector. |
| `swash` 0.2 | `bamboo-font` | Mapa de caracteres, métricas y rasterizado de contornos a máscara de 8 bits. Las ligaduras (incremento 5) usarán el shaping de `rustybuzz`/`harfrust`, no `swash`. |
| `memmap2` 0.9 | `bamboo-font` | La fuente se mapea en memoria en lugar de leerse a un `Vec` ([memoria.md](../../memoria.md#técnicas-por-componente)). |
| `wgpu` | workspace | Se activa la característica `wgsl` (hasta ahora no había *shaders*). |

`fontdb` (búsqueda por nombre de familia) se introducirá con la configuración de fuentes (incrementos 4 y 5). Aquí basta con una lista fija de rutas del sistema: `/System/Library/Fonts/Menlo.ttc`, `Monaco.ttf`, `Courier.ttc`.

## Reparto de responsabilidades
```
bamboo-term   Cell, Grid, Terminal (+ vte::Perform), damage        sin GPU ni fuentes
bamboo-font   Font: carga, métricas de celda, rasterizado          sin GPU
bamboo-render Atlas de glifos, pipeline de celdas, Renderer        depende de bamboo-term y bamboo-font
bamboo-app    hilo lector → Terminal compartido → redibujado
```
`bamboo-render` depende de `bamboo-term` para leer celdas y del daño. Es una dependencia directa y de solo lectura; cuando `bamboo-ui` calcule el *layout* (incrementos 8 y 9) se revisará si conviene una vista intermedia.

## `bamboo-term`
- `Cell { ch: char, style: u16, flags: u16 }` con `#[repr(C)]`, 8 bytes (R1).
- `Grid`: `Vec<Cell>` de `rows × cols`, fila a fila. Desplazar es un `copy_within` y limpiar la última fila (15 KB en 80×24). Cuando llegue el historial (incremento 6) se sustituye por un anillo.
- `Terminal { grid, cursor, saved_cursor, pending_wrap, cursor_visible, damage }`.
  - **Ajuste diferido**: al escribir en la última columna se activa `pending_wrap`; el siguiente carácter imprimible baja de línea (con desplazamiento si hace falta) y escribe en la columna 0. Cualquier movimiento explícito del cursor lo limpia. Es lo que esperan zsh y los programas de pantalla completa.
  - **Daño**: un bitset por fila (`Vec<bool>`) y un indicador de «todo». Mover el cursor daña la fila de origen y la de destino. `take_damage` devuelve las filas y limpia.
  - Las secuencias no soportadas llegan igualmente a `Perform` y no hacen nada: `vte` ya delimita correctamente su final, así que no desincronizan el flujo.
- Los parámetros CSI usan los valores por defecto del estándar (`0` y `1` se tratan como 1 en los movimientos) y se acotan a la rejilla.

## `bamboo-font`
- `Font::load()` recorre las rutas, mapea el archivo con `memmap2` y elige la cara regular dentro de la colección. Mantiene el mapa vivo y construye `swash::FontRef` por referencia.
- `CellMetrics { width, height, baseline }` en píxeles enteros: avance de `M` a `puntos × escala`, y altura = ascendente + descendente + interlineado redondeado. Se calcula con el tamaño en píxeles `size_pt × scale_factor` (14 pt por defecto, según [configuracion.md](../../configuracion.md)).
- `Font::rasterize(ch) -> Vec<u8>` devuelve un mapa de `width × height` bytes con el glifo ya colocado sobre la línea base y recortado a la celda. Se reutiliza un `ScaleContext` interno para no asignar por glifo. Sin *hinting* (en Retina no aporta).

## `bamboo-render`
- **Atlas**: textura `R8Unorm` de 512×512. Las ranuras miden una celda, así que un glifo cabe siempre y la asignación es trivial: la ranura `n` está en `(n % por_fila, n / por_fila)`. La ranura 0 queda en blanco para las celdas vacías. `HashMap<char, u32>` de caché. Si se llena, se vacía el mapa y se vuelve a empezar, marcando daño total; el crecimiento por páginas y el LRU descritos en [tipografia.md](../../tipografia.md#atlas-de-glifos) llegan con el incremento 5, cuando haya más glifos y fuentes. La subida a la GPU usa `queue.write_texture` y no se conserva copia.
- **Pipeline**: un único pipeline con `draw(6 vértices, N instancias)` y mezcla simple. Instancia de 16 bytes: `col: u16`, `row: u16`, `glyph: u32`, `fg: u32`, `bg: u32` (RGBA8).
  - El vértice calcula la posición en píxeles: `margen + (col, row) × celda`, más la esquina del cuadrado; la convierte a coordenadas de pantalla con el tamaño de la superficie.
  - El fragmento muestrea la máscara en `ranura_origen + posición_en_celda` y devuelve `mix(bg, fg, cobertura)`.
  - Un *uniform* con tamaño de superficie, de celda, margen, tamaño del atlas y ranuras por fila. Se reescribe al cambiar el tamaño de la ventana o la escala.
- **Instancias**: un buffer persistente de `rows × cols` instancias. `render` recorre solo las filas dañadas, resuelve la ranura de cada carácter (rasterizando si es nuevo), compone los colores (con el cursor intercambiado) y las sube con `queue.write_buffer` por fila.
- **Frame y reintentos**: `Renderer::update(&mut Terminal)` sube las instancias de las filas dañadas y `Renderer::present()` dibuja y presenta. Se separan para que el `Terminal` solo esté bloqueado durante `update` y el hilo lector nunca espere al *vsync*. `present` devuelve `false` si la superficie estaba obsoleta o agotó el tiempo, y la aplicación pide otro redibujado.
- **Latencia de frames**: `desired_maximum_frame_latency = 1` (antes 2). Con 2, macOS llegaba a usar tres *drawables* de la cadena de intercambio y el *footprint* subía a 36 MB tras una ráfaga de salida; con 1 queda entre 26 y 31 MB. La latencia de entrada además es menor.
- **Mezcla en espacio gamma**: la superficie es no sRGB (decisión de H0.2) y los colores y la cobertura se mezclan tal cual, como hacen los emuladores de terminal habituales.

## `bamboo-app`
- `Arc<Mutex<Terminal>>`. El hilo lector bloquea, ejecuta `parser.advance`, desbloquea y, si no hay un aviso pendiente (`AtomicBool` con `swap`), envía `UserEvent::Output` por el `EventLoopProxy`. El manejador de `Output` limpia la marca y llama a `request_redraw`. Así una ráfaga grande (`cat` de un archivo) produce un redibujado por *frame*, no uno por lectura.
- Al crear la ventana se construye la fuente con el factor de escala real, se calcula el tamaño de la rejilla (`80 × celda + 2 × margen`) y se pide `request_inner_size` con él. Después se crea el PTY (80×24, como en H1.1).
- `ScaleFactorChanged`: se recrean la fuente y el atlas, se recalcula el *uniform* y se marca daño total.

## Cómo se verifica el dibujado sin mirar la ventana
`GridRenderer` es independiente de la superficie: recibe cualquier `RenderPass`. Los tests de `grid.rs` dibujan un `Terminal` en una textura `Rgba8Unorm`, copian los píxeles a un buffer y comprueban celda a celda el fondo, el primer plano, el cursor y las actualizaciones parciales. Si no hay GPU se saltan. Con `BAMBOO_SNAPSHOT_DIR=<carpeta>` guardan además cada captura como PNG (`png` como dependencia de desarrollo), útil para revisar el resultado a ojo.

## API final de `bamboo-term`
`Processor` envuelve el `vte::Parser` para que la aplicación no dependa de `vte`. El daño se consulta con `damaged_rows()` y se limpia con `clear_damage()`; `damage_all()` fuerza un redibujado completo.

## Límites conocidos
- Con más de ~450 glifos distintos a la vez en pantalla, los que no caben en el atlas se dibujan en blanco tras vaciarlo una vez. En uso normal no ocurre; el crecimiento del atlas llega con el incremento 5.
- Cada carácter ocupa su propia ranura aunque la fuente lo dibuje con el mismo glifo `.notdef`.
- Al arrancar, winit envía un `ScaleFactorChanged` con el mismo factor; se ignora para no recrear el atlas.

## Decisiones y alternativas descartadas
- **Ranuras del tamaño de la celda y un cuadrado por celda** frente a un cuadrado por glifo y una pasada de fondos aparte: un solo `draw`, sin ordenación y con el fondo gratis. El coste es que un glifo más ancho que la celda se recorta; los anchos dobles se tratan en el incremento 5.
- **Glifo `.notdef` visible** para caracteres ausentes (iconos Nerd Font de un prompt, por ejemplo) frente a dejarlo en blanco: delata la falta de fallback en vez de ocultarla. El fallback llega en el incremento 5.
- **`Mutex` sobre el `Terminal`** frente a un canal de mensajes: la sección crítica es de microsegundos y evita copiar el grid. Se revisará si aparece contención con volúmenes grandes.
- **`copy_within` en lugar de un anillo** para desplazar: 15 KB por línea nueva es irrelevante a 80×24 y el anillo se justifica con el historial.
- **Atlas con vaciado total al llenarse** en lugar de LRU: ASCII y Latín-1 caben de sobra; el LRU se implementa cuando haya fuentes de fallback.
