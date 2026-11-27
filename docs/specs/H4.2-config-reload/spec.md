# Spec H4.2 — Recarga en caliente

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h42-recarga-en-caliente)

**Estado: Verificada**

## Alcance
Con Bamboo abierto, guardar el archivo `.conf` aplica los cambios sin reiniciar: tamaño de fuente, colores, paleta, padding y cursor. Un hilo vigila el archivo y avisa a la ventana; la ventana vuelve a leer la configuración, la compara con la que tiene y actualiza solo lo que cambió. En particular, el atlas de glifos solo se regenera si cambia el tamaño de la fuente.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| La acción `reload_config` y su atajo de teclado (necesitan el sistema de atajos) | Incremento 7 |
| Aviso en la interfaz de los errores y `bamboo +validate-config` | H4.3 |
| `include` y `theme` (vigilar también los archivos incluidos) | H4.4 |
| `background-opacity` y `background-blur` | H4.5 |
| Aplicar `font-family` en caliente | Incremento 5, con la fuente |
| Claves que necesiten reinicio: de las que se aplican hoy, ninguna. Cuando una clave así llegue (por ejemplo `macos-option-as-alt`, que es un atributo de la ventana al crearla) la tabla de claves la marcará y la recarga avisará de que necesita reinicio | La historia de esa clave |
| Vigilar un directorio que no existía al arrancar | No se hace (decisión 3) |
| Un menú de la barra de macOS «Recargar configuración» (como el de Ghostty) | Más adelante, si hace falta (decisión 8) |

## Requisitos

**Vigilancia**
- **R1** Al arrancar, Bamboo vigila, sin recursión, el directorio de cada una de las tres ubicaciones posibles del archivo (`$BAMBOO_CONFIG`, `$XDG_CONFIG_HOME/bamboo/` y `~/.config/bamboo/`) que exista, y solo reacciona a los eventos de archivos con el nombre de esas ubicaciones. Se vigila el directorio y no el archivo para que funcione con los editores que guardan escribiendo un archivo nuevo y renombrándolo sobre el anterior (`vim`, la mayoría de los editores gráficos), y para que crear el archivo con Bamboo abierto también cuente.
- **R2** La vigilancia no tiene hilo propio: usa el que crea `notify` para FSEvents, bloqueado hasta que hay un evento (sin sondeo y sin temporizador). Su callback avisa al bucle de eventos con `UserEvent::ConfigChanged`, que se apila como máximo una vez a la vez, como `Output`. Una ráfaga de eventos (un guardado suele producir varios) se agrupa en una sola recarga en el bucle de eventos: la recarga se hace cuando pasan 50 ms sin eventos nuevos, y mientras tanto el bucle espera con un plazo (`WaitUntil`); sin ráfaga pendiente espera sin plazo (`Wait`).
- **R3** Si no se puede crear la vigilancia (por ejemplo, ningún directorio existe), Bamboo arranca igual y lo registra: la configuración solo se lee al arrancar, como en H4.1.

**Recarga**
- **R4** Al recibir `ConfigChanged`, la ventana vuelve a hacer la búsqueda de H4.1 (`bamboo_config::load`), de modo que un archivo nuevo de más prioridad pasa a ser el que vale. Los avisos de líneas inválidas se registran con su número, y el resto del archivo se aplica, como al arrancar. Las claves que ya no aparecen vuelven a su valor por defecto.
- **R5** Si en ese momento ninguna ubicación tiene archivo (guardado atómico en curso, o archivo borrado) o no se puede leer, se conserva la configuración que había y se registra un aviso. Borrar el archivo no devuelve la ventana a los valores por defecto.
- **R6** Si la configuración nueva da los mismos `Settings` que la actual, no se hace nada: ni se redibuja ni se toca el atlas.

**Aplicación de los cambios**
- **R7** `background`, `foreground`, `cursor-color` y `palette`: el renderer actualiza sus colores y vuelve a construir todas las filas, el color de fondo de la ventana y del margen cambia en el siguiente frame, y `Terminal` recibe los colores por defecto nuevos para responder a `OSC 10` y `OSC 11`. No se toca el atlas.
- **R8** `window-padding-x` y `window-padding-y`: el renderer cambia el margen y la aplicación recalcula las filas y las columnas con el tamaño de la ventana, avisando a `Terminal` y a la shell si cambian, como al redimensionar. No se toca el atlas.
- **R9** `font-size`: el renderer reconstruye la fuente y el atlas, la aplicación da a `Terminal` el nuevo tamaño de celda en píxeles, recalcula filas y columnas, actualiza el tamaño mínimo de la ventana y avisa a la shell. Es el único cambio que regenera el atlas.
- **R10** En los cambios de R8 y R9 la ventana no cambia de tamaño: la cuadrícula gana o pierde celdas, igual que con un cambio de escala (H1.3).
- **R11** `cursor-style` y `cursor-blink`: `Terminal` recibe el estilo por defecto nuevo. El estilo actual solo cambia si coincidía con el estilo por defecto anterior, es decir, si ningún programa lo había cambiado con DECSCUSR; si un programa lo cambió, se respeta hasta que pida el valor por defecto (`CSI 0 SP q`) o se reinicie.
- **R12** `font-family` se lee y se ignora, como al arrancar.

**Rendimiento**
- **R13** Desde que se guarda el archivo hasta que se dibuja el frame con el cambio pasan menos de 200 ms, medido con la ventana real: la espera de 50 ms de R2 forma parte de ese plazo.
- **R14** Con la vigilancia activa, la CPU en reposo es ≈ 0 % y el `footprint` en reposo no cambia respecto a H4.1 (con foco y cursor parpadeando es la excepción aceptada de H2.2; sin parpadeo o sin foco, ≈ 30 MB). Se mide antes y después, con el cursor fijo para que el ruido de la GPU no tape la diferencia. Si la vigilancia (con la señal de R16) suma más de 1 MB, se reconsidera: se pasa a la recarga manual, con la señal o con un menú.

**Disparador manual**
- **R16** La señal `SIGUSR2` recarga la configuración igual que un guardado, sin esperar los 50 ms de R2. Sirve cuando la vigilancia no funciona (R3, el directorio que no existía) y desde un terminal ajeno: `kill -USR2 $(pgrep -x bamboo)`. Una señal que llega antes de que la ventana esté lista se ignora.

**Documentación**
- **R15** `configuracion.md` dice que la recarga es automática, qué claves se aplican en caliente y cuáles necesitan reinicio (hoy, ninguna de las que se aplican), y la limitación de R3 y la del directorio que no existía. La plantilla de `bamboo +show-config --default` indica en cada clave si se aplica en caliente.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| El vigilante avisa de un guardado, también atómico | R1, R2 | Tests de `bamboo-config` o del módulo del vigilante con un directorio temporal: escribir el archivo, reescribirlo, guardarlo con archivo temporal y renombrado, y crearlo; cada uno produce un aviso; un archivo con otro nombre no | Pasa (4 tests con FSEvents real y un directorio temporal: crear, escribir, guardar con renombrado y borrar; otro nombre no avisa) |
| Una ráfaga es una recarga | R2 | Test del agrupador con instantes sintéticos: varios eventos seguidos dan un único aviso 50 ms después del último | Pasa (tests de `Debounce` con instantes sintéticos) |
| Sin vigilancia no se rompe | R3 | Test: con directorios inexistentes la creación del vigilante falla o queda vacía sin hacer `panic` y la aplicación sigue | Pasa (test: sin directorios la vigilancia falla con error y `start_config_watch` lo registra y sigue) |
| La recarga lee de nuevo y aplica solo lo que cambió | R4–R6 | Tests de `Settings`: la comparación de dos configuraciones da la lista de cambios (colores, paleta, padding, fuente, cursor) y vacía si son iguales; un archivo borrado conserva la configuración | Pasa (tests de `Settings::diff` y de `read_config`: archivo ausente o ilegible da `None` y se conserva la configuración) |
| El atlas solo se regenera con la fuente | R7–R9 | Tests de píxeles y de contadores del renderer: cambiar colores, paleta o padding no reinicia el atlas ni sus glifos; cambiar `font-size` sí; cambiar los colores reconstruye todas las filas y cambia el fondo | Pasa (tests de renderer con la GPU real y contador `atlas_rebuilds`) |
| El cursor por defecto cambia sin pisar a un programa | R11 | Tests de `bamboo-term`: cambiar el estilo por defecto mueve el actual si no se había tocado, y no si un programa usó DECSCUSR | Pasa (4 tests de `bamboo-term`) |
| La ventana mantiene su tamaño | R10 | Test de la lógica de filas y columnas (`grid_dimensions`) y manual en la ventana: cambiar `font-size` y padding con la ventana abierta | Pasa (probado por el usuario en su ventana real; latencia medida en 62–64 ms) |
| Recarga en la ventana real | R4–R9, R13 | Manual: con Bamboo abierto, cambiar en el archivo `font-size`, los colores, una entrada de `palette`, el padding y el cursor, guardando con `vim` y con otro editor; los cambios se ven al instante; un error de sintaxis avisa en el registro y el resto se aplica; el tiempo medido (registro con marca de tiempo) es < 200 ms | Pasa (probado por el usuario en su ventana real; latencia medida en 62–64 ms) |
| La señal recarga | R16 | Manual: cambiar el archivo sin guardarlo de forma que el vigilante lo vea (o con la vigilancia desactivada) y enviar `kill -USR2`; y test del manejo de la señal que pone el aviso en el bucle | Pasa (test: `SIGUSR2` llama al manejador; y con la aplicación real el registro muestra la recarga sin espera) |
| CPU y memoria | R14 | `footprint` y CPU en reposo antes y después de la vigilancia, con el cursor fijo, registrado en [memoria.md](../../memoria.md); si suma más de 1 MB, se reconsidera | Pasa (ver `memoria.md`: 32,3 → 32,4 MB, +0,1 MB, y 0,00 s de CPU en 10 s) |
| Documentación | R15 | `configuracion.md` y la plantilla de `--default` | Pasa |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **Dependencia nueva: `notify`, y un solo hilo.** Es la que ya recoge `arquitectura.md` para la vigilancia. En macOS usa FSEvents, que avisa en pocos milisegundos y sin sondeo, y trae su propio hilo; Bamboo no añade otro, y el agrupado de ráfagas se hace en el bucle de eventos. Alternativa: mirar la fecha del archivo cada cierto tiempo; descartada porque obliga a un temporizador despierto y a elegir entre latencia y CPU (el plazo de 200 ms obligaría a sondear muchas veces por segundo). Se usa la 8.2 (8.2.2) y no la 9.0.0, que se publicó dos días antes de implementar la historia. Los hilos están bloqueados en reposo: coste esperado de cientos de KB, que se mide (R14) en lugar de suponerlo.
2. **Se vigila el directorio, no el archivo (R1).** Es lo único que funciona con los guardados atómicos y con la creación del archivo.
3. **Si el directorio no existía al arrancar, no se vigila (R3).** Crear `~/.config/bamboo/` con Bamboo abierto exige reiniciar. Vigilar el padre y reajustar las vigilancias cuando aparezca es más código para un caso raro; se documenta.
4. **Borrar el archivo conserva la configuración actual (R5).** El momento entre el borrado y el renombrado de un guardado atómico se ve igual que un archivo borrado, y volver a los valores por defecto produciría un parpadeo de colores en cada guardado.
5. **El aviso de "requiere reinicio" llega con la primera clave que lo necesite (fuera de alcance).** La historia lo pide, pero hoy ninguna clave aplicada lo necesita; implementar el mecanismo sin ninguna clave que lo use sería código muerto. Queda en la tabla de claves como una marca que esa historia añadirá, y `configuracion.md` ya lo documenta.
6. **El estilo del cursor que eligió un programa se respeta (R11).** Es lo que hace cualquier terminal: la configuración es el valor por defecto, no una orden permanente sobre lo que el programa pide.
7. **El plazo de 200 ms se mide a mano, no en un test automático (R13).** Un test con el reloj real dependería del sistema de archivos de la CI y sería inestable; el vigilante y el agrupador sí tienen tests con instantes sintéticos.
8. **`SIGUSR2` como válvula de escape, y el menú de la barra más adelante (R16).** La señal cubre los casos en que la vigilancia no llega y se puede probar sin interfaz. Escuchar una señal necesita otro hilo bloqueado (con `signal-hook`), que cuenta en la medición de R14. Si la recarga automática costara demasiado, o se prefiriera un disparador visible como el de Ghostty, se añade el menú «Recargar configuración» sin cambiar el resto: lo que se recarga es lo mismo.
