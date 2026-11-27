# Spec H2.1 — Colores y estilos

Historia: [incremento-02-colores-cursor.md](../../historias/incremento-02-colores-cursor.md#h21-colores-y-estilos)

**Estado: Verificada**

## Alcance
SGR completo: colores de 16, 256 y truecolor para primer plano, fondo y subrayado; negrita, tenue, cursiva, subrayado (simple, doble, rizado, punteado y rayado, con color propio), tachado, inverso y oculto. Los estilos se internan en una tabla por sesión y las celdas guardan solo el índice. Hasta aquí todo se dibujaba monocromo.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Paleta, colores por defecto y "negrita en colores brillantes" configurables desde el `.conf` | Incremento 4 |
| Parpadeo del texto (SGR 5 y 6): se guarda en el estilo pero no se anima | Más adelante (el parpadeo del cursor es H2.2) |
| Sobrelineado (SGR 53) | Más adelante |
| Guardar y restaurar el estilo con `ESC 7` / `ESC 8` | Incremento 3 (modos y estado del terminal) |
| Consultas y cambios de colores por OSC (`OSC 4`, `10`, `11`, `12`) | Incremento 10 |
| Emoji en color y fuentes de fallback | Incremento 5 |

## Requisitos
**Estilos (`bamboo-term`)**
- **R1** `Style` agrupa primer plano, fondo y color de subrayado (`Color`: por defecto, índice 0–255 o RGB), la forma del subrayado (`Underline`: ninguno, simple, doble, rizado, punteado, rayado) y los atributos booleanos (negrita, tenue, cursiva, inverso, oculto, tachado, parpadeo).
- **R2** `StyleTable` interna los estilos: estilos iguales comparten índice, el índice 0 es siempre el estilo por defecto y la tabla crece con el número de estilos **distintos**, no con el texto. Admite hasta 65 536 estilos; con la tabla llena, los estilos nuevos usan el estilo por defecto en lugar de fallar.
- **R3** `Cell` sigue ocupando 8 bytes. La celda guarda solo el índice del estilo.
- **R4** `Terminal` mantiene un *pen* (el estilo actual). Un cambio de SGR no añade nada a la tabla hasta que se escribe un carácter con ese estilo.

**SGR (`bamboo-term`)**
- **R5** Se interpretan: `0` (reinicio, también `CSI m` sin parámetros), `1`, `2`, `3`, `4`, `5`/`6`, `7`, `8`, `9`, `21`, `22`, `23`, `24`, `25`, `27`, `28`, `29`, `30–37`, `38`, `39`, `40–47`, `48`, `49`, `58`, `59`, `90–97` y `100–107`. Lo demás se ignora sin alterar el resto de la secuencia.
- **R6** `38`, `48` y `58` aceptan la forma con punto y coma (`38;5;n`, `38;2;r;g;b`) y la forma con dos puntos (`38:5:n`, `38:2:r:g:b`, `38:2::r:g:b`). Con punto y coma consumen solo sus parámetros: lo que sigue (`38;2;1;2;3;1;4`) se aplica. Una componente mayor que 255 se trunca a 255; una secuencia incompleta se ignora.
- **R7** `4:n` elige la forma del subrayado (`0` ninguno, `1` simple, `2` doble, `3` rizado, `4` punteado, `5` rayado); `4` solo es simple y `21` es doble.
- **R8** Borrado con el color de fondo actual (*background color erase*): `J`, `K`, `X`, `@`, `P`, `L`, `M` y el desplazamiento por `LF` y `RI` rellenan con un espacio cuyo estilo conserva **solo** el fondo del *pen*. Con el fondo por defecto, la celda es `Cell::BLANK`. `ESC c` reinicia también el *pen*.

**Fuente (`bamboo-font`)**
- **R9** `Font` carga las caras regular, negrita, cursiva y negrita cursiva del archivo de la fuente (Menlo las trae en `Menlo.ttc`). Una cara que el archivo no tiene se dibuja con la regular. La celda se calcula siempre con la regular, así que la rejilla no cambia con el estilo. `rasterize` recibe la cara.

**Dibujado (`bamboo-render`)**
- **R10** Los colores se resuelven en el dibujado: por defecto → colores de `GridSettings`; índices 0–15 → paleta ANSI fija (Tokyo Night); 16–231 → cubo 6×6×6 con niveles `0, 95, 135, 175, 215, 255`; 232–255 → grises `8 + 10·n`; RGB → tal cual.
- **R11** Inverso intercambia primer plano y fondo; tenue mezcla el primer plano un 37,5 % hacia el fondo; oculto dibuja el texto con el color del fondo. El subrayado usa su color propio si se pidió con `58`; si no, el del texto ya resuelto.
- **R12** El atlas distingue la cara: un mismo carácter en negrita y en regular ocupa dos ranuras.
- **R13** El subrayado y el tachado se dibujan en el *shader*, no en el atlas. La instancia pasa de 16 a 20 bytes (color del subrayado y byte de decoraciones). El subrayado va justo bajo la línea base, ocupa todo el ancho de la celda (las celdas contiguas se unen) y se sube si la celda no tiene espacio. El tachado cruza la zona media del texto.
- **R14** El cursor de bloque sigue intercambiando los colores de la celda por los del cursor, con cualquier estilo debajo.
- **R15** El *damage* no cambia: cambiar solo el estilo de una fila daña solo esa fila.

**Memoria**
- **R16** La tabla de estilos no crece de forma ilimitada: repetir el mismo estilo no añade entradas (test) y un test con `dhat` comprueba que una ráfaga de texto coloreado repetido no cambia el heap vivo. RSS con una sesión ≤ 35 MB.

## Límites conocidos
- **Tabla llena**: un programa que genere más de 65 536 estilos distintos (por ejemplo, un degradado truecolor de fondo y primer plano a la vez en cada celda durante mucho tiempo) vería las celdas nuevas con el estilo por defecto. La tabla de una sesión no se compacta; se registra un aviso.
- **Color de las celdas con índice caducado**: no existe, porque la tabla nunca borra entradas.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| SGR completo, incluidos `38;2` / `48;2` y `58` | R5–R8 | Tests de `bamboo-term`: básicos y brillantes, 256, truecolor en las tres formas, recorte y secuencias truncadas, subrayado (formas y color), cada atributo al activarse y desactivarse, reinicios, secuencias partidas en trozos, borrado con fondo | Pasa (75 tests de `bamboo-term`) |
| Colores y estilos se ven | R9–R14 | Tests que dibujan en una textura fuera de pantalla y comprueban píxeles: primer plano y fondo por paleta y RGB, inverso, oculto, tenue, negrita y cursiva con tinta distinta, cada forma de subrayado, color de subrayado, tachado, borrado con fondo y actualización parcial idéntica al redibujado completo | Pasa (58 tests de `bamboo-render`, 26 de dibujado fuera de pantalla; instantáneas revisadas a ojo) |
| Pasan los scripts de prueba de colores | R5–R14 | `scripts/colors.sh` en la ventana real: 16, 256, degradado truecolor, estilos, subrayados con color y borrado con fondo; `ls --color` y el prompt de zsh. Instantánea de la misma pantalla en un test (`BAMBOO_SNAPSHOT_DIR`) | Pasa (instantánea en test y `scripts/colors.sh` en la ventana real, confirmado por el usuario: 16, 256, truecolor, estilos, subrayados, borrado con fondo; `ls --color` y el prompt de zsh) |
| Estilos internados en una tabla; las celdas guardan el índice | R2–R4, R16 | Tests: `size_of::<Cell>() == 8`; estilos iguales comparten índice; 1 500 repeticiones de tres estilos dejan una tabla de 3; el pen sin usar no añade; tabla llena | Pasa (tests de `bamboo-term` y `cell_is_8_bytes`) |
| Control de memoria | R16 | `footprint` con la sesión en reposo, registrado en [memoria.md](../../memoria.md) | Pasa (30 MB de *footprint* en `release` con la ventana pequeña, registrado en `memoria.md`; test de `dhat`: 100 000 líneas más con los mismos estilos no cambian el heap, y falla si se quita la deduplicación) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa (fmt, clippy y tests en local y CI en verde) |
