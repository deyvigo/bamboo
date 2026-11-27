# Spec H4.4 — Temas e include

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h44-temas-e-include)

**Estado: Verificada**

## Alcance
El archivo `.conf` puede traer otros archivos con `include = ruta` y elegir un tema con `theme = nombre`. Bamboo trae cuatro temas dentro del binario y acepta también un tema en un archivo propio. Los errores de un archivo incluido salen con su propio archivo y línea, y la recarga en caliente (H4.2) vigila también los archivos incluidos.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Una carpeta de temas del usuario (`~/.config/bamboo/themes/`): un tema propio se da por ruta | No se hace; decisión 3 |
| `bamboo +list-themes`: los nombres están en `configuracion.md` | No se hace; no está en la lista de acciones |
| `include` opcional (`?ruta`), patrones (`*.conf`) y condiciones | No se hacen |
| `background-opacity` y `background-blur` | H4.5 |
| Vigilar un directorio que no existía al recargar (el mismo límite de H4.2) | No se hace |
| Aplicar `selection-background` y la tipografía de los temas | Incremento 5 |

## Requisitos

**`include`**
- **R1** `include = ruta` lee ese archivo en el punto donde está la línea, como si sus líneas estuvieran ahí: las líneas siguientes (y las claves de después) pueden cambiar lo que fijó. Una clave repetible (`palette`, `font-family`) se acumula en orden a través de los archivos, y `clave =` sin valor restablece el valor por defecto también dentro de un archivo incluido.
- **R2** La ruta es relativa al **directorio del archivo que contiene el `include`**, no al directorio de trabajo. Una ruta absoluta se usa tal cual y `~/` se expande a `$HOME`. Una ruta vacía es un error de esa línea.
- **R3** Un ciclo (un archivo que se incluye a sí mismo o que, por otros, vuelve a incluirse) se detecta y se avisa en la línea del `include` que lo cierra, con la cadena de archivos: ``include cycle: a.conf -> b.conf -> a.conf``. Ese `include` se salta y el resto se aplica. Como respaldo, la profundidad máxima es 10 archivos anidados y el máximo total son 64 archivos leídos; pasar de eso se avisa igual que un ciclo.
- **R4** Un `include` de un archivo que no existe, no se puede leer o no es UTF-8 se avisa en su línea y se salta; el resto se aplica.
- **R5** Un error dentro de un archivo incluido sale con **el archivo incluido y su línea** (``tema.conf:2: …``), no con los del archivo principal.

**`theme`**
- **R6** `theme = nombre` elige un tema incluido en Bamboo. Hay cuatro: `tokyo-night` (es el aspecto por defecto), `dracula`, `gruvbox-dark` y `solarized-dark`. Cada uno fija `background`, `foreground`, `cursor-color` y las 16 primeras entradas de `palette`.
- **R7** El valor es una ruta, no un nombre, si contiene `/`, empieza por `~` o termina en `.conf`. Una ruta de tema se resuelve igual que la de `include` (R2) y el archivo se lee como un archivo de configuración normal.
- **R8** Un tema es **la base del archivo en el que aparece**: se aplica antes que las demás líneas de ese archivo, esté donde esté la línea `theme`. Así lo que el usuario escribe (`background = …`) gana siempre al tema, vaya antes o después de él. `theme` no es repetible: si aparece varias veces vale la última.
- **R9** Un nombre de tema desconocido se avisa en su línea con la lista de los que hay, y con una sugerencia si se parece a uno (``unknown theme `tokio-night`; did you mean `tokyo-night`?``). Un tema por ruta que no existe se avisa como un `include` (R4). El resto se aplica.
- **R10** Un archivo de tema no puede contener `theme`: la línea se avisa (``a theme cannot choose another theme``) y se salta. Sí puede contener `include`.

**Aplicación y recarga**
- **R11** La configuración resultante tiene la misma forma que hoy: `Config`. El renderer y `Terminal` no cambian ni saben de archivos incluidos.
- **R12** La recarga en caliente vigila el archivo principal y **todos los archivos que se leyeron** (incluidos y temas por ruta) y reacciona al guardar cualquiera de ellos. Después de cada recarga, la lista de archivos vigilados se ajusta a los que acaba de leer: un `include` nuevo se empieza a vigilar y uno quitado se deja de vigilar. Un archivo cuyo directorio no existe no se vigila (límite de H4.2).
- **R13** Cuando el error de la configuración está en un archivo incluido, el título de la ventana (H4.3) muestra el nombre de ese archivo con la línea: ``Bamboo: configuration error, tema.conf:2: …``. Si el error es del archivo principal, el título es el de hoy.
- **R14** `bamboo +validate-config [RUTA]` sigue los `include` y los `theme` y da los errores de cada archivo con el suyo (``RUTA:LÍNEA: mensaje``). `bamboo +show-config` imprime la configuración ya resuelta, sin las líneas `include` ni `theme`.

**Plantilla y documentación**
- **R15** La plantilla de `bamboo +show-config --default` incluye `theme` e `include`, con su descripción y los nombres de los temas. `configuracion.md` documenta las dos claves, la regla de R8, la de R2, los límites de R3, los cuatro temas y cómo escribir uno propio, y `docs/ejemplos/` lleva un ejemplo de tema.

**Memoria**
- **R16** Los temas incluidos son texto dentro del binario (unos 700 bytes cada uno) y solo se leen cuando se pide uno. No se guarda ninguna copia de los archivos leídos: tras construir `Config` solo queda la lista de rutas para vigilar. El `footprint` en reposo no cambia.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `include` lee el archivo en su sitio y gana lo último | R1 | Tests de `bamboo-config` con un sistema de archivos inyectado: el valor de antes lo cambia el include, el de después cambia el del include, `palette` acumula entre archivos, `clave =` restablece dentro de un include | Pasa (tests de `bamboo-config` con un sistema de archivos en memoria) |
| Las rutas son relativas al archivo que incluye | R2 | Tests: dos niveles de carpetas, absoluta, `~/` y vacía | Pasa |
| Los ciclos se detectan | R3 | Tests: a sí mismo, A→B→A y A→B→C→A, el aviso trae la cadena; profundidad 11 y más de 64 archivos; el resto se aplica | Pasa (a sí mismo, A→B→A, B→C→B, con puntos en la ruta, profundidad 11 y más de 64 archivos) |
| Un include que falla no para lo demás | R4 | Tests: no existe, ilegible y no UTF-8 | Pasa |
| Los errores traen el archivo incluido | R5 | Tests: el aviso de una línea de un include tiene su `file` y su `line` | Pasa |
| Al menos tres temas incluidos | R6 | Tests: los cuatro existen, se leen sin avisos, fijan fondo, texto, cursor y 16 colores, y cada uno es distinto de los otros; `tokyo-night` da el mismo aspecto que la configuración por defecto (fondo, texto, cursor y paleta) | Pasa (cuatro) |
| Nombre o ruta | R7 | Tests de la regla (con `/`, `~`, `.conf`, y sin ellos) y un tema por ruta relativa | Pasa |
| El tema es la base | R8 | Tests: `background` antes y después de `theme` ganan igual; `theme` repetido vale el último; un tema dentro de un include es base de ese include | Pasa |
| Un tema desconocido avisa | R9, R10 | Tests: el mensaje lista los temas, sugiere `tokyo-night` para `tokio-night`; `theme` dentro de un tema se salta | Pasa |
| La recarga sigue los archivos incluidos | R12 | Tests del vigilante con un directorio temporal: guardar un incluido avisa; añadir un `include` empieza a vigilar su archivo; quitarlo lo deja de vigilar | Pasa (3 tests del vigilante con directorios temporales y FSEvents real) |
| El título nombra el archivo del error | R13 | Tests de `window_title` | Pasa |
| `+validate-config` y `+show-config` | R14 | Tests de `commands.rs` y con el binario real: un error en un include sale con su ruta; `+show-config` imprime el resultado sin `include` | Pasa (tests de `commands.rs` y 2 con el binario real) |
| Tema y recarga en la ventana real | R6–R12 | Manual: con Bamboo abierto, cambiar `theme = dracula` y ver los colores; editar un archivo incluido y ver el cambio al guardarlo; poner un error en él y ver el título | Pasa (probado por el usuario en su ventana real: cambio de tema, `font-size` y error en un archivo incluido, y título con el archivo) |
| Documentación | R15 | `configuracion.md`, plantilla y ejemplo | Pasa (`configuracion.md`, plantilla y `ejemplos/tema.conf`, que se lee sin avisos) |
| Memoria | R16 | `footprint` en reposo con un tema y varios `include`, en `memoria.md` | Pasa (ver `memoria.md`: 32,4 a 32,5 MB, y +33 KB de binario) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **El tema es la base del archivo, no se aplica en la posición de su línea (R8).** Es lo que hace Ghostty y lo que espera quien escribe `theme = dracula` y después `background = #000000`: lo suyo gana. La alternativa, tratar `theme` como un `include` más, haría que un `background` escrito *antes* del tema se perdiera sin aviso.
2. **Nombre o ruta por una regla fija (R7):** `/`, `~` o `.conf` significan ruta. Evita buscar un nombre primero como tema y luego como archivo, que haría que un archivo `dracula` junto al `.conf` cambiara el tema sin querer.
3. **Cuatro temas dentro del binario y ninguna carpeta de temas del usuario (R6).** Son texto estático, cuestan unos 3 KB y no hay nada que buscar en disco. Un tema propio se da por ruta (`theme = ~/temas/mio.conf`). Una carpeta `themes/` (con la regla de búsqueda y el orden con los incluidos) se puede añadir después sin cambiar nada de esto. Los cuatro son una propuesta mía: dime si prefieres otros (el mínimo de la historia es tres).
4. **Un tema no puede elegir otro tema (R10), pero sí usar `include`.** Evita las cadenas de temas y deja los ciclos para la regla de `include`, que ya los controla.
5. **Los límites de profundidad 10 y de 64 archivos (R3)** son un respaldo contra cadenas de enlaces simbólicos y otros casos que la detección por ruta no ve. Son mucho más de lo que se usa; si te parece poco o mucho, se cambia.
6. **Un `include` que falla es un aviso, no un error fatal (R4),** igual que una línea inválida: el resto se aplica. Un archivo incluido que falta por un guardado atómico en curso dura un instante; con la recarga de H4.2, si el principal falta se conserva la configuración y si falta un incluido solo se avisa.
7. **La recarga reajusta lo que vigila tras cada lectura (R12).** Es más código en el vigilante que solo vigilar los tres sitios de siempre, pero sin él los incluidos no recargarían, que es lo único que de verdad se espera de `include`.
8. **El título nombra el archivo cuando el error no es del principal (R13),** porque un «line 2» sin archivo mandaría a mirar la línea equivocada.
