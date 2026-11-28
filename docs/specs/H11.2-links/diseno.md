# Diseño H11.2

Enlaces: [spec](spec.md), [H2.1](../H2.1-colors-styles/spec.md) (estilos internados), [H6.3](../H6.3-low-memory-history/spec.md) (historial), [H11.1](../H11.1-search/diseno.md) (líneas lógicas), [H11.5](../H11.5-ime-preedit/diseno.md) (celdas leídas a través de un añadido).

## Dónde se engancha
```
bamboo-term    style.rs: Style gana link: u16 (0 = ninguno)                                       R1, R2
               terminal/links.rs: LinkTable (id, uri) -> u16; OSC 8; link_at(row, col) -> Link    R1–R4
               terminal/search.rs: Reader y LineText (líneas lógicas) se comparten con links.rs  R3
bamboo-render  grid.rs: set_link_hover(rangos por fila): subrayado simple en esas celdas          R5
bamboo-app     links.rs: target(uri) -> Open | Reveal, open; app.rs: cmd + puntero, mano, cmd+clic R5–R7
```

## `OSC 8`
- `osc_dispatch` con `[b"8", params, uri @ ..]`: el URI se vuelve a unir con `;` (vte parte por `;`). Vacío → `pen.link = 0`. Si no, `links.intern(id, uri)` y `pen.link = índice`; así `intern` del estilo da un índice nuevo por enlace y las celdas no cambian de tamaño.
- `LinkTable { links: Vec<LinkKey>, indices: HashMap<LinkKey, u16> }` con `LinkKey { id, uri }`: el índice 0 es «ninguno». Sin `id`, dos `OSC 8` con el mismo URI comparten entrada, y el enlace señalado son las celdas contiguas con ese índice en la línea lógica; con `id`, todas las de la vista con ese índice.
- `SGR 0` y `DECRC` no cambian `pen.link`: el hipervínculo no es un atributo.
- `ESC c` pone `pen.link = 0`.

## Encontrar el enlace bajo el puntero
- `Terminal::link_at(row, col) -> Option<Link { uri: String, cells: Vec<(fila de la vista, primera, última)> }>`.
- Si la celda tiene `link != 0`: el enlace son las celdas de la línea lógica con el mismo `link` contiguas a ella (y, con `id`, todas las de la vista con ese índice).
- Si no: se lee la línea lógica (el `Reader` de la búsqueda, ahora `pub(super)`) y se buscan los inicios de esquema; para cada uno, el final según R3; si el rango contiene la columna, ese es el enlace. Las celdas se dan en filas de la vista, cortadas a lo que se ve.

## Pintar
- Como los resaltados de la búsqueda: `GridRenderer::set_link_hover(Vec<(row, first, last)>)`, y las filas cuyo rango cambia se reconstruyen. En `cell_instance`, `look.underline = Single` y su color el del texto.

## Aplicación
- `Gui.link: Option<Link>` (el señalado). `update_link()` se llama al mover el puntero, en `ModifiersChanged` y tras cada frame con `cmd` pulsado: con `cmd` y el puntero sobre el terminal, `terminal.link_at(celda)`; si cambia, `renderer.set_link_hover` y el icono (`CursorIcon::Pointer` o el de siempre).
- En `mouse_input`, antes de la selección y del ratón del programa: botón izquierdo pulsado con `cmd` y `self.link` → `links::open(uri)`, y la pulsación y su suelta no hacen nada más.
- `links::target(uri, hostname) -> Option<Target>`: `Open(uri)` para `http`, `https`, `ftp` y `mailto` (el esquema sin distinguir mayúsculas), `Reveal(ruta)` para un `file://` local (host vacío, `localhost` o el de este Mac, con la ruta decodificada, como en `OSC 7`); `None` para el resto.
- `links::open(target)`: `open <url>` o `open -R <ruta>`, con `std::process::Command` (sin shell), sin esperar. Un fallo se registra.

## Alternativas descartadas
- **Un campo de enlace en `Cell`**: la haría crecer de 8 a 10 o 12 bytes en todo el historial.
- **Detectar con `regex`**: un crate más para cinco prefijos y unas reglas de final.
- **Detectar en todo lo que se ve en cada frame**: solo hace falta la línea bajo el puntero.
