# Spec H4.5 — Transparencia

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h45-transparencia)

**Estado: Verificada**

> **Nota (H4.7):** R4 y R6 se refieren al aspecto, no a cómo se logra: con opacidad menor que 1 el renderer ya no pinta un velo propio en el fondo por defecto (alfa 0), porque el color de la ventana (R15) ya lo pone y apilarlos dejaba el contenido más opaco que la barra. Solo con la pantalla invertida sigue llevando la opacidad. Ver [H4.7](../H4.7-single-veil/spec.md).

## Alcance
Dos claves nuevas del `.conf` dan transparencia y desenfoque al fondo de la ventana:
- `background-opacity` (0 a 1): cuánto se ve del fondo. Con 1, Bamboo se ve exactamente igual que hoy.
- `background-blur` (`false`, `true` o un entero de 0 a 100): desenfoque de lo que hay detrás de la ventana, con los mismos valores que en Ghostty. Solo se nota si la opacidad es menor que 1.

La barra de título y los botones de la ventana se estilan igual que el fondo (R15). El texto no se vuelve transparente: la historia pide que la legibilidad no sufra. Las dos claves se aplican en caliente (H4.2) y se pueden fijar en un tema (H4.4).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Hacer también translúcidas las celdas con fondo explícito (`background-opacity-cells` en Ghostty) | No se hace; decisión 1 |
| Una acción para alternar la opacidad con un atajo (`toggle_background_opacity`) | Incremento 7, con los atajos |
| Materiales del sistema (`NSVisualEffectView`, el modo claro y oscuro de macOS) y los valores `macos-glass-regular` y `macos-glass-clear` de Ghostty (macOS 26+) | No se hace |
| Transparencia y desenfoque fuera de macOS | Bamboo solo tiene macOS |
| Opacidad distinta con la ventana sin foco | No se hace |

## Requisitos

**Claves**
- **R1** `background-opacity`: número de 0 a 1, defecto `1`. `0.8` deja pasar el 20 % de lo que hay detrás. Un valor fuera de rango, no numérico o `NaN` se avisa (``expects a number from 0 to 1``) y la clave queda en su defecto, como `font-size`.
- **R2** `background-blur`: `false`, `true` o un entero de 0 a 100, defecto `false`. `false` y `0` son sin desenfoque, `true` es la intensidad 20 y un entero es esa intensidad. Cualquier otro valor (un negativo, más de 100, un decimal o un texto) se avisa (``expects true, false or a whole number from 0 to 100``) y la clave queda en su defecto. Los valores `macos-glass-*` de Ghostty no se admiten (fuera de alcance).
- **R3** Las dos claves están en la tabla de claves: salen en `bamboo +show-config`, en la plantilla de `--default` (con «se aplica al guardar») y se pueden poner en un tema o en un archivo incluido. Dejan de estar en la lista de claves ignoradas sin aviso.

**Qué se vuelve transparente**
- **R4** La opacidad se aplica solo al **fondo por defecto**: las celdas cuyo fondo no cambió ningún programa, el margen del `window-padding-*` y el resto de la ventana. Con la pantalla invertida (DECSCNM, `?5`), el fondo por defecto es el color de texto y también se aplica.
- **R5** Se quedan **opacos** los píxeles del texto, los subrayados y los tachados, las celdas con un fondo explícito (SGR `40`–`47`, `100`–`107`, `48;5;N` y `48;2;R;G;B`), las celdas en vídeo inverso y el cursor. Un programa con barra de estado de color (`vim`, `htop`, `less`) la sigue viendo igual.
- **R6** El borde suavizado del texto mezcla con la opacidad del fondo y no deja un halo: la opacidad de un píxel va de la del fondo (cobertura 0) a 1 (cobertura total).
- **R7** `OSC 11` sigue respondiendo el color de `background` sin transparencia: los programas deciden si el fondo es claro u oscuro por el color, y la opacidad no es parte de él.

**Opaco igual que hoy**
- **R8** Con `background-opacity = 1` la ventana y la superficie son opacas, como hoy: los píxeles son idénticos a los de antes de esta historia y no hay coste de composición. La ventana solo se vuelve transparente con una opacidad menor que 1.

**Aplicación y recarga**
- **R9** Las claves se aplican al arrancar y en la recarga (H4.2): cambiar la opacidad reconstruye las filas y el color de limpieza, sin tocar el atlas de glifos; pasar de 1 a menos de 1 (o al revés) cambia la transparencia de la ventana y el modo de la superficie sin reiniciar. Cambiar el desenfoque solo cambia el desenfoque.
- **R10** El desenfoque lo hace el sistema detrás de la ventana, con el radio de `background-blur`; Bamboo no desenfoca nada por su cuenta. Con `0` se quita. Si el sistema no lo admite, no pasa nada y se registra un aviso.
- **R11** Cambiar `font-size`, el padding, los colores o el cursor con transparencia activa sigue funcionando como en H4.2.

**Rendimiento y memoria**
- **R12** Con transparencia, cada frame cuesta lo mismo que antes (un solo `draw`, sin mezcla extra), y el cursor que parpadea sigue sin escribir nada en la GPU. Con opacidad 1 nada cambia.
- **R13** El `footprint` en reposo con `background-opacity = 0.8` y `background-blur = 30` no supera en más de 1 MB al de opacidad 1 (con el cursor fijo, para que el ruido de la GPU no tape la diferencia). Si lo supera, se reconsidera el diseño antes de aceptarlo.

**Documentación**
- **R15** La barra de título y los botones de la ventana cuentan como parte del fondo: la barra es transparente y muestra el color de `background` con la opacidad de `background-opacity`, y el desenfoque también la cubre. Cambiar `background` u opacidad en caliente la cambia a la vez que el contenido. El título sigue siendo visible (lleva el aviso de errores de H4.3). Con la pantalla invertida (`?5`) la barra sigue el `background` de la configuración, no el invertido.
- **R14** `configuracion.md` documenta las dos claves, qué se vuelve transparente y qué no (R4, R5), que el desenfoque solo se ve con transparencia, y el límite de macOS. `docs/ejemplos/bamboo.conf` sigue leyéndose sin avisos.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Las claves se validan y salen en la plantilla | R1–R3 | Tests de `bamboo-config`: los límites (0 y 1, 0 y 100), `true` y `false` del desenfoque, los valores fuera de rango o mal escritos con su mensaje, el defecto, `+show-config` y la plantilla; el ejemplo sigue sin avisos | Pasa (tests de `bamboo-config`, incluidos `true` y `false`) |
| Solo el fondo por defecto es translúcido | R4, R5, R6 | Tests de píxeles del renderer con la GPU real: una celda vacía y el margen tienen la opacidad pedida; un píxel de texto con cobertura total es opaco y del color del texto; una celda con `41`, `48;5;N` o en vídeo inverso es opaca; el cursor es opaco; el borde del texto queda entre las dos | Pasa (tests de píxeles con la GPU: fondo, margen, texto sin halo, fondos de color, inverso y cursor) |
| Con la pantalla invertida | R4 | Test: con `?5` el fondo por defecto (ahora el color del texto) tiene la opacidad pedida | Pasa |
| `OSC 11` no cambia | R7 | Test: la respuesta con opacidad menor que 1 es la de siempre | Pasa (la opacidad no entra en el color que recibe `Terminal`; test en `settings.rs`) |
| Opacidad 1 es igual que hoy | R8 | Tests de píxeles: con `1` todos los píxeles de las pruebas existentes salen idénticos y con alfa 255; la superficie usa el modo opaco (test de la función que lo elige) | Pasa (todos los píxeles opacos y `alpha_mode_for` elige `Opaque`) |
| La recarga cambia la opacidad y el desenfoque | R9, R10, R11 | Tests de `Settings::diff` (`opacity`, `blur`) y del renderer (cambiar la opacidad reconstruye las filas y no toca el atlas; cruzar el 1 cambia el modo de superficie); manual en la ventana | Pasa (tests, tres recargas en la app real y probado por el usuario en su ventana) |
| Transparencia y desenfoque en la ventana real | R4–R10 | Manual: con `background-opacity = 0.8` y `background-blur = 30` se ve lo de detrás, desenfocado; el texto es nítido; la barra de estado de `vim` es opaca; cambiar los valores y volver a `1` en caliente funciona | Pasa (probado por el usuario en su ventana real) |
| Coste en memoria | R12, R13 | `footprint` en reposo con y sin transparencia, con el cursor fijo, en `memoria.md` | Pasa (ver `memoria.md`: transparente 31,9 a 32,1 MB frente a 32,4 a 32,6 MB opaco) |
| La barra de título sigue el fondo | R15 | Manual en la ventana real: con `background = #102040` y `background-opacity = 0.6` la barra y el contenido tienen el mismo color y translucidez, con el desenfoque a ambos lados; al cambiar el archivo cambian a la vez | Pasa (probado por el usuario en su ventana real) |
| Documentación | R14 | `configuracion.md` y el ejemplo | Pasa (`configuracion.md`, sección Transparencia) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **Solo el fondo por defecto es translúcido, no los fondos explícitos (R4, R5).** Es lo que hace Ghostty por defecto y lo que protege la legibilidad: la barra de estado de `vim` o la selección de `htop` no deben dejar ver el escritorio a través de un texto de color. La alternativa (todo translúcido) es una opción aparte que se puede añadir más adelante.
2. **El desenfoque respeta el radio de `background-blur` (R2, R10), con una llamada directa a la API privada del sistema.** `winit` solo ofrece activar o desactivar el desenfoque con un radio fijo de 80, y la clave está documentada como un entero (el ejemplo usa `20`). Llamar nosotros a la misma función (`CGSSetWindowBackgroundBlurRadius`, la que usan `winit` y Terminal.app) permite elegir la intensidad, a cambio de unas 40 líneas con `unsafe` y de obtener el número de ventana por `objc2`. Si prefieres no añadir `unsafe`: cualquier valor mayor que 0 (y `true`) activaría el desenfoque con el radio fijo de `winit`, y se documenta así.
3. **Con `background-opacity = 1` la ventana sigue opaca (R8).** Tener la ventana siempre transparente costaría composición en todos los usuarios por una función que usan pocos. El cambio de modo se hace en caliente al cruzar el 1.
4. **Un valor fuera de rango es un error, no se recorta (R1, R2),** como `font-size`: `background-opacity = 5` avisa y se queda en 1 en lugar de aplicar 1 sin decir nada.
5. **`background-blur` acepta `true`, `false` o un entero de 0 a 100 (R2), como Ghostty.** `true` vale 20, la intensidad que Ghostty considera razonable. El tope de 100 es mío: Ghostty avisa de que las intensidades altas pueden dar renderizado raro y problemas de rendimiento. Si macOS admite más y lo quieres, se sube.
6. **El límite de memoria es +1 MB (R13).** Si no se cumple, esta historia no se cierra: se mide primero con la implementación, antes de pedir tu visto bueno al resultado.
