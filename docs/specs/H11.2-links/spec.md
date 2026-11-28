# Spec H11.2 — Enlaces

Historia: [incremento-11-comodidades.md](../../historias/incremento-11-comodidades.md#h112-enlaces)

**Estado: Verificada**

## Alcance
Hoy Bamboo ignora `OSC 8` (lo registra como no soportado) y no reconoce las URLs del texto: para abrir una hay que seleccionarla, copiarla y pegarla en el navegador. Esta historia hace que, con `cmd` pulsado, el enlace bajo el puntero se subraye y el puntero sea una mano, y que `cmd+clic` lo abra con la aplicación del sistema. Hay dos clases de enlace: las URLs que Bamboo detecta en el texto y los hipervínculos que un programa marca con `OSC 8` (`ls --hyperlink`, `gcc`, `delta`), que guardan su destino aunque el texto diga otra cosa.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Rutas sin esquema (`src/main.rs:12`) que abran el editor | Más adelante, si se pide |
| Subrayar los enlaces siempre, sin `cmd` | No se pide (decisión 1) |
| Mostrar el destino de un `OSC 8` en una burbuja | Más adelante, si se pide |
| Configurar los esquemas o desactivar la detección | Más adelante, si se pide |
| Abrir con el teclado (sin ratón) | No se pide |

## Requisitos

**Hipervínculos `OSC 8` (`bamboo-term`)**
- **R1** `OSC 8 ; params ; URI ST` empieza un hipervínculo y `OSC 8 ; ; ST` lo termina: el texto que se escribe mientras tanto lleva ese destino, en la pantalla, en el historial y tras el reflow. `params` puede tener `id=…`: celdas separadas con el mismo `id` y el mismo URI son el mismo enlace (un enlace partido por el ancho o redibujado a trozos). Un URI vacío, de más de 2048 bytes o con caracteres de control no empieza nada.
- **R2** El destino va en el estilo de la celda, que ya se interna por sesión: una celda sigue ocupando 8 bytes. Los destinos se guardan una vez por sesión en una tabla de como mucho 4096 enlaces; llena, el texto nuevo se escribe sin enlace (decisión 4). `ESC c` termina el hipervínculo abierto pero no vacía la tabla, que usa el historial.

**Detectar URLs (`bamboo-term`)**
- **R3** En el texto se reconocen las URLs que empiezan por `http://`, `https://`, `ftp://`, `file://` o `mailto:`. Terminan en un blanco, en `<`, `>`, `"`, `` ` `` o en un carácter de control; los signos finales `.`, `,`, `:`, `;`, `!`, `?`, `'` no cuentan, y un `)` o `]` final solo cuenta si abre otro dentro de la URL (`https://es.wikipedia.org/wiki/Rust_(lenguaje)`). Una URL puede cruzar filas partidas por el ancho (`WRAPLINE`), no un salto de línea real (como la búsqueda, H11.1).
- **R4** Un hipervínculo `OSC 8` gana a una URL detectada en las mismas celdas.

**Señalar y abrir (`bamboo-app`, `bamboo-render`)**
- **R5** Con `cmd` pulsado y el puntero sobre un enlace, todas sus celdas que se ven se subrayan (subrayado simple, del color de su texto) y el puntero es una mano. Al soltar `cmd`, al salir del enlace o al cambiar el texto debajo, se quita. Se recalcula al mover el puntero, al pulsar o soltar `cmd` y en cada frame mientras `cmd` está pulsado.
- **R6** `cmd+clic` (botón izquierdo) sobre un enlace lo abre con `open` (la aplicación que el sistema tenga para el esquema; un `file://` no se abre, se muestra en Finder con `open -R`, decisión 3; si el archivo no existe, el aviso «File not found» lo dice, porque Finder no dice nada) y no selecciona ni llega al programa, aunque el programa use el ratón (`vim` con `mouse=a`). Solo se abren `http`, `https`, `ftp`, `mailto` y `file` (decisión 3); un `OSC 8` con otro esquema se señala pero no se abre, y se registra el esquema (no el URI). Fuera de un enlace, `cmd+clic` hace lo de hoy.
- **R7** El URI se pasa a `open` como un solo argumento, sin shell, así que su texto no puede ejecutar nada.

**Documentación**
- **R8** Se actualizan `atajos.md` (`cmd+clic`), `interfaz.md`, `memoria.md` y la tabla de specs; `OSC 8` deja de estar en la lista de secuencias no soportadas si la hay.

**Memoria**
- **R9** Sin enlaces no se reserva nada. Con ellos: la tabla de destinos (como mucho 4096 entradas de hasta 2048 bytes, en la práctica unas decenas de bytes cada una) y un estilo más por enlace distinto. La detección lee solo la línea lógica bajo el puntero y no guarda nada entre frames salvo el enlace señalado.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `cmd+clic` abre la URL detectada | R3, R5–R7 | Tests de `bamboo-term`: esquemas, finales, paréntesis, una URL partida por el ancho y no por un salto de línea. Tests de `bamboo-render`: el subrayado de las celdas señaladas. Tests de la lógica de abrir (esquemas permitidos, argumento único). Manual: `echo https://github.com/deyvigo/bamboo` y `cmd+clic`; dentro de `vim` con `mouse=a`; una URL larga partida en dos filas | Pasa (tests de `bamboo-term`, `bamboo-render` y `links.rs`) y manual |
| Soporte de hipervínculos OSC 8 | R1, R2, R4 | Tests de `bamboo-term`: inicio y fin, `id` en dos trozos, en el historial y tras el reflow, URI inválido, tabla llena, `ESC c`. Manual: `printf '\e]8;;https://example.com\e\\\\enlace\e]8;;\e\\\\\n'` y `ls --hyperlink=auto` (GNU `ls`) con `cmd+clic` | Pasa (tests de `bamboo-term`) y manual |
| Documentación | R8 | `atajos.md`, `interfaz.md`, `memoria.md`, tabla de specs | Hecho |
| Memoria | R9 | Test del tamaño de `Cell` (8 bytes) y de la tabla llena | Pasa (tamaño de `Cell` y tabla llena) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Los enlaces solo se señalan con `cmd` pulsado** (subrayado y mano), como en Ghostty o iTerm2. Así no cambia nada de lo que se ve hasta que se busca un enlace. Alternativa: subrayar siempre los `OSC 8`, o también al pasar el puntero sin `cmd`.
2. **`cmd+clic` gana al programa que usa el ratón**: `cmd` no se puede enviar a un programa en un evento de ratón (xterm solo tiene `shift`, `alt` y `ctrl`), así que no se pierde nada. Alternativa: con el ratón del programa activo, `cmd+clic` le llega como un clic.
3. **Solo `http`, `https`, `ftp`, `mailto` y `file`**, con `open`; **un `file://` se muestra en Finder** (`open -R`) y nunca se abre ni se ejecuta: un programa podría esconder tras un texto inocente un `file://…/algo.command` que macOS ejecutaría en Terminal. Su ruta se decodifica (`%20`) y solo vale con el host vacío, `localhost` o el nombre de este Mac.
4. **El destino en el estilo y una tabla de 4096 enlaces por sesión**, que no se vacía mientras la sesión vive. Es lo más barato (las celdas no crecen) y 4096 enlaces distintos sobran para una sesión normal. Alternativa: una tabla que se limpie cuando ninguna celda use un enlace, que obliga a recorrer el historial.
5. **La rama sale de `main`** (`feat/links`).
