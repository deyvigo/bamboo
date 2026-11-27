# Spec H4.1 — Archivo de configuración

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h41-archivo-de-configuración)

**Estado: Verificada**

## Alcance
Bamboo lee un archivo `.conf` al arrancar y aplica el tamaño de fuente, los colores, la paleta, el padding y el cursor. Sin archivo, o con claves mal escritas, arranca con los valores de hoy. `bamboo +show-config` imprime la configuración efectiva y `bamboo +show-config --default`, una plantilla comentada. El crate `bamboo-config` guarda el parser, los valores por defecto y la búsqueda del archivo; no depende del renderer ni de la ventana.

Con `font-size` configurable, la ventana puede abrirse con una fuente pequeña: es lo que hacía falta para pasar `vttest` (H3.3).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Recarga en caliente y la acción `reload_config` | H4.2 |
| Aviso en la interfaz, `bamboo +validate-config` y mensajes con sugerencias | H4.3 |
| `include` y `theme` | H4.4 |
| `background-opacity` y `background-blur` | H4.5 |
| Aplicar `font-family` (elegir la fuente, el fallback y `+list-fonts`); aquí solo se lee y se valida | Incremento 5 |
| `font-weight`, `font-features`, `line-height`, `letter-spacing` y `font-ligatures-cursor` | Incremento 5 |
| `selection-background` | Incremento 5 (selección) |
| `shell`, `macos-option-as-alt`, `working-directory`, pestañas, barra lateral, historial y atajos | Sus incrementos |
| El estilo del parpadeo (`BlinkStyle`) | No se configura |

## Requisitos

**Archivo y ubicación**
- **R1** El archivo es el primero que exista, en este orden: `$BAMBOO_CONFIG`, `$XDG_CONFIG_HOME/bamboo/bamboo.conf` y `~/.config/bamboo/bamboo.conf`. Una variable vacía o sin definir se salta. Si `$BAMBOO_CONFIG` apunta a un archivo que no existe se avisa (es un error del usuario) y se sigue con los demás. Sin ningún archivo, se usan los valores por defecto sin avisar.
- **R2** Un archivo que no se puede leer o no es UTF-8 se avisa y se usan los valores por defecto. Un archivo vacío o solo con comentarios es válido.

**Sintaxis**
- **R3** Una línea es `clave = valor`; los espacios alrededor de la clave, del `=` y del valor se ignoran. Las líneas vacías se ignoran.
- **R4** Un comentario empieza con `#` al principio de la línea, o con `#` precedido de un espacio y seguido de un espacio o del final de la línea. Así `#1a1b26` es un color y `# fallback` es un comentario.
- **R5** `clave =` sin valor restablece esa clave a su valor por defecto. Una clave no repetible que aparece varias veces vale lo que dice la última. `palette` es repetible: cada línea fija una entrada y la última de cada número gana. `font-family` es repetible y se acumula en orden.
- **R6** Una línea inválida (sin `=`, clave desconocida o valor inválido) se salta, se avisa con su número de línea y el resto del archivo se aplica. Las claves documentadas en `configuracion.md` que aún no se aplican se ignoran sin aviso. Los avisos van al registro (`tracing`).

**Claves**
- **R7** `font-size`: número de 4 a 128 (puntos), defecto `14`. `font-family`: texto, repetible, sin efecto todavía (decisión 1).
- **R8** `background`, `foreground` y `cursor-color`: color `#rrggbb` (seis dígitos hexadecimales, con o sin mayúsculas). Defectos `#1a1b26`, `#c0caf5` y, sin definir, el valor de `foreground`.
- **R9** `palette`: `N=#rrggbb` con `N` de 0 a 255. La paleta por defecto es la de hoy: los 16 colores ANSI, el cubo 6×6×6 y los 24 grises. Los programas ven estos colores en SGR (`38;5;N`, `30`–`37`, `90`–`97`); `OSC 10` y `OSC 11` responden `foreground` y `background`.
- **R10** `window-padding-x` y `window-padding-y`: enteros de 0 a 256 (puntos), defectos `8` y `6`.
- **R11** `cursor-style` (`block`, `bar` o `underline`, defecto `block`) y `cursor-blink` (`true` o `false`, defecto `true`) dan el cursor al arrancar y al restablecer con `ESC c` y con `CSI 0 SP q` (DECSCUSR 0). Un programa lo cambia como siempre con DECSCUSR 1–6.
- **R12** Con la configuración por defecto, Bamboo se ve exactamente igual que antes de esta historia: mismos colores, paleta, padding, tamaño de fuente y cursor.

**Aplicación**
- **R13** La configuración se lee una vez, al arrancar, antes de crear la ventana, y la aplicación la convierte a los tipos del renderer y de `Terminal`. El renderer recibe la paleta como una tabla de 256 colores (768 bytes) y `Terminal` el estilo de cursor por defecto; ninguno guarda la configuración entera.
- **R14** `Terminal::set_default_colors` recibe `foreground` y `background` configurados, para responder a `OSC 10` y `OSC 11` con ellos.

**Línea de comandos**
- **R15** `bamboo +show-config` imprime en la salida estándar la configuración efectiva en formato `.conf`, con todas las claves de esta historia y sus valores. `bamboo +show-config --default` imprime la plantilla comentada: cada clave con su descripción, sus valores posibles y su valor por defecto. Ninguno abre una ventana ni lanza una shell. Se generan de la misma tabla de claves que usa el parser, de modo que no pueden divergir de él.
- **R16** Cualquier otra acción que empiece por `+`, o una opción no reconocida, imprime un error en la salida de errores y termina con código 2.
- **R17** La salida de `+show-config` se vuelve a leer sin avisos y da la misma configuración.

**Memoria**
- **R18** Leer el archivo no cambia el `footprint` en reposo: la configuración no se retiene tras el arranque salvo la tabla de la paleta (768 bytes).

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Sin archivo, Bamboo arranca con los valores de hoy | R1, R2, R12 | Tests de `bamboo-config`: los defectos coinciden con los valores de antes (fuente 14, `#1a1b26`, `#c0caf5`, padding 8 y 6, bloque que parpadea, y los 256 colores de la paleta); un archivo vacío, solo con comentarios o ilegible da lo mismo | Pasa (tests de `bamboo-config` y de `Settings`) |
| La ubicación | R1 | Tests de `bamboo-config` con un entorno simulado: el orden, las variables vacías, `$BAMBOO_CONFIG` inexistente y el último caso, sin archivo | Pasa (tests de `bamboo-config` con entorno y sistema de archivos simulados) |
| Sintaxis y comentarios | R3–R5 | Tests de `bamboo-config`: espacios, líneas vacías, `#` de comentario y de color, `clave =`, repetidas y `palette` | Pasa (tests de `bamboo-config`) |
| Errores sin abortar | R6 | Tests de `bamboo-config`: cada tipo de error se registra con su número de línea y las demás líneas se aplican; las claves documentadas sin aplicar no avisan | Pasa (tests de `bamboo-config` y de integración) |
| Valores de cada clave | R7–R11 | Tests de `bamboo-config`: cada clave con un valor válido, en los límites y con valores fuera de rango o mal escritos | Pasa (tests de `bamboo-config`, incluido el archivo de ejemplo de la documentación) |
| La paleta llega a la pantalla | R9, R13 | Test del renderer: una celda con `38;5;N` o `41` se dibuja con el color de la paleta recibida y no con el de antes | Pasa (test de píxeles del renderer) |
| Los colores por defecto responden a OSC | R14 | Test de `bamboo-app` o de `Terminal`: `OSC 10 ; ?` y `OSC 11 ; ?` contestan los colores configurados | Pasa (tests de `OSC 10` y `OSC 11` de `Terminal` con colores dados, que son los que la aplicación toma de la configuración) |
| El cursor por defecto | R11 | Tests de `bamboo-term`: `Terminal` arranca con el estilo recibido, `ESC c` y `CSI 0 SP q` vuelven a él y `CSI 2 SP q` lo cambia | Pasa (tests de `bamboo-term`) |
| Los comandos | R15–R17 | Tests de integración de `bamboo-app` que ejecutan `bamboo +show-config --default`, `+show-config` y una acción desconocida; la plantilla vuelve a leerse y da los valores por defecto, y la salida efectiva vuelve a leerse y da lo mismo | Pasa (tests de `commands.rs` y de integración del binario) |
| En la ventana real | R7–R13 | Manual: un `bamboo.conf` con otro `font-size`, colores, una entrada de `palette` (se ve con `scripts/colors.sh`), padding y cursor; y sin archivo la ventana es igual a la de antes | Pasa (con `bamboo-test.conf` se ven la fuente de 10 puntos, los colores, el padding, el cursor de barra roja y la paleta en `scripts/colors.sh`, con rojo en verde y azul en magenta; sin archivo la ventana se ve igual que antes) |
| Memoria | R18 | `footprint` en reposo con y sin archivo, igual que en H3.4 | Pasa (27 MB con archivo y cursor fijo; 73 MB sin archivo con el cursor parpadeando y 31 MB en la lectura siguiente, como en H2.2; ver memoria.md) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **`font-family` se lee pero no se aplica (R7).** Hoy la fuente es Menlo fija, sin búsqueda por nombre; elegir una familia, su fallback y `+list-fonts` es el incremento 5. `font-size` sí se aplica ya, y con eso se puede probar `vttest`.
2. **Qué es un comentario (R4).** `#` al principio, o precedido y seguido de espacio. Es lo que permite los comentarios al final de línea del ejemplo (`# fallback`) y a la vez colores como `#1a1b26`. Hay que actualizar la sintaxis de `configuracion.md`, que solo dice que `#` inicia un comentario.
3. **Errores solo en el registro (R6).** Con número de línea, pero el aviso en la interfaz y `+validate-config` son de H4.3. Las claves documentadas que aún no existen se ignoran sin avisar, para que copiar `docs/ejemplos/bamboo.conf` no llene el registro de ruido.
4. **`+show-config` efectivo, además de la plantilla (R15).** La historia pide solo `--default`; la otra sale del mismo código y sirve para comprobar qué se aplica. Ambos salen de una tabla de claves, así no se desincronizan del parser.
5. **El crate `bamboo-config` es dueño de la paleta por defecto (R9, R13).** Hoy está en `bamboo-render`; pasa a `bamboo-config`, y el renderer recibe la tabla de 256 colores. Así hay una sola fuente de verdad.
6. **`$BAMBOO_CONFIG` inexistente avisa y sigue con las otras ubicaciones (R1).** La alternativa es no arrancar o usar solo los valores por defecto; no abortar está en la línea de la sintaxis de la documentación.
7. **`macos-option-as-alt` queda fuera.** El comentario del código dice que lo pondrá el archivo, pero no está en la lista de la historia; se hace con el resto de la shell.
