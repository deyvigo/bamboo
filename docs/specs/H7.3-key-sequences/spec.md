# Spec H7.3 — Secuencias leader

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h73-secuencias-leader)

**Estado: Verificada**

## Alcance
Un atajo puede tener varios pasos: `keybind = ctrl+a>c=copy` (pulsar `ctrl+a` y, después, `c`). Hoy [H7.2](../H7.2-keybind-config/spec.md) acepta esas líneas y las ignora. Esta historia las hace funcionar: la tabla pasa a ser un **trie**, un `Sequencer` recuerda los pasos pulsados, `keybind-sequence-timeout` limita la espera entre pasos, un indicador dice que hay una secuencia pendiente y una tecla que no la completa la cancela sin perder lo que el usuario tecleó.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Un indicador dibujado dentro de la ventana (aviso abajo a la derecha) | [H7.8](../../historias/incremento-07-atajos.md#h78-avisos-en-pantalla); aquí se usa el título de la ventana (decisión 1) |
| `send_text:` | H7.4 |
| `bamboo +list-keybinds` (que listará las secuencias) | H7.5 |
| Las acciones de pestañas, barra lateral, etc. | Su incremento. Una secuencia con una de esas acciones se valida y se ignora, como una línea de un solo paso |
| Secuencias con el ratón | No se hace |

## Requisitos
**Sintaxis (`bamboo-input`)**
- **R1** Un atajo es uno o más **pasos** separados por `>`: `ctrl+a>c`, `ctrl+a>ctrl+b>x`. Cada paso se lee como en H7.2 (modificadores y tecla, con los mismos nombres). Un paso vacío (`ctrl+a>`, `>c`) es un error («no key after the modifiers») y un paso mal escrito avisa como cualquier atajo. Desde esta historia **todos los pasos se validan**, también los de una línea con una acción de otro incremento; en H7.2 la línea entera se ignoraba.
- **R2** `Directive::Bind` y `Directive::Unbind` llevan la secuencia (un `Vec<Trigger>` con al menos un paso). La forma canónica une los pasos con `>` y la lee de vuelta con el mismo resultado (`+show-config`).

**La tabla (trie)**
- **R3** `Keybinds` es un trie: cada nodo es **una acción** o **un prefijo** con sus hijos, nunca las dos cosas. `ctrl+a` no puede ser a la vez un atajo y el principio de `ctrl+a>c`. `len()` cuenta las acciones.
- **R4** `with_directives` aplica en orden: `Bind(secuencia, acción)` crea los prefijos que falten (si en el camino había una acción, ese nodo pasa a prefijo y la acción desaparece) y pone la acción en la hoja (si había un prefijo con hijos, desaparecen). `Unbind(secuencia)` quita ese nodo con todo lo que cuelga de él y los prefijos que se quedan sin hijos. `clear` vacía el trie. Por tanto la última definición gana, como hasta ahora.
- **R5** `Keybinds::lookup(camino, tecla, alternate)` dice qué hay tras los pasos `camino` más `tecla`: `Action(&Action)`, `Prefix` (hay más pasos) o `None`. Una acción de `main_screen_only` en la pantalla alternativa es `None` (R8 de H7.1). `get(trigger, alternate)` de H7.1 sigue valiendo para un solo paso.
- **R6** Los atajos por defecto de H7.1 son todos de un paso. Una secuencia del usuario que **empieza por** uno de ellos (`cmd+k>x=…`) lo sustituye por un prefijo, sin aviso, como cualquier atajo de por defecto que el usuario sobrescribe.

**El `Sequencer` (`bamboo-input`, sin winit, con el reloj como argumento)**
- **R7** `Sequencer::press(binds, trigger, bytes, alternate, now) → Outcome` recibe cada pulsación con los bytes que `encode` daría para esa tecla (o `None` si no daría ninguno) y devuelve:
  - `Action(acción)`: la pulsación completa un atajo (de uno o varios pasos); la secuencia pendiente se borra.
  - `Pending`: la pulsación es un prefijo; se guarda con sus bytes y se fija el plazo `now + timeout`.
  - `Cancelled { replay, consumed }`: había una secuencia pendiente y la tecla no la sigue. La secuencia se borra; `replay` son los bytes de las teclas pendientes, en orden, para escribirlos en el shell. `consumed` es verdadero solo si la tecla era `escape` sin atajo (R9): entonces no se procesa más.
  - `Unbound`: no hay secuencia pendiente ni atajo: la tecla sigue su camino normal (`encode`).
  Tras un `Cancelled` con `consumed` falso, quien llama **vuelve a procesar la misma tecla** con la secuencia ya vacía: puede ser un atajo, el principio de otra secuencia o una tecla normal.
- **R8** **Plazo.** `expire(now) → Option<Vec<bytes>>`: si hay una secuencia pendiente y `now` pasó del plazo, la borra y devuelve lo mismo que `replay`. `deadline()` da el plazo vigente para despertar el bucle de eventos. Cada paso nuevo **renueva** el plazo (la espera máxima es entre pasos, no de toda la secuencia).
- **R9** `escape`, si no sigue ningún atajo, **cancela sin enviar nada**: es la forma de abortar un líder sin que el shell reciba `^A`. Si `escape` sí continúa un atajo (`ctrl+a>escape=…`), es un paso normal.
- **R10** Una tecla de la que `encode` no da bytes (una combinación con `cmd` sin atajo) puede ser un paso de una secuencia, y si se cancela no aporta bytes al `replay`.
- **R11** `cancel()` borra la secuencia pendiente **sin** devolver bytes. Se usa cuando la ventana pierde el foco y cuando la tabla cambia con una recarga (el trie nuevo puede no tener ese prefijo).
- **R12** `pending()` da los pasos pendientes (para el indicador) y `pending_text()` los escribe: `ctrl+a …`, `ctrl+a ctrl+b …` (la forma canónica de cada paso, separados por un espacio, y `…` al final).

**Configuración**
- **R13** `keybind-sequence-timeout` (defecto `1000ms`, recarga en caliente, fuera de `PENDING`): dígitos y una unidad `ms` o `s` (sin unidad son ms), de `0` a `60s`. **`0` no tiene plazo**: la secuencia espera hasta otra tecla o `escape`. Un valor no válido avisa como las demás claves. `+show-config` lo escribe en la unidad mayor que lo da exacto (`1s`, `500ms`) y la plantilla trae el defecto.
- **R14** `Settings` guarda el plazo (`Option<Duration>`, `None` con `0`); `Changes` marca el cambio. El plazo vigente es el de `Settings` en el momento de pulsar el paso.

**Conflictos**
- **R15** Hay conflicto entre dos líneas del usuario (desde el último `clear`) cuando una secuencia es **igual o prefijo** de la otra y no tienen la misma acción. Avisa en la línea de la segunda («`ctrl+a>c` conflicts with `ctrl+a`, bound to `copy` at bamboo.conf:3; the last one wins»); la última prevalece (R4). Dos líneas iguales con la misma acción, y un `unbind` posterior, no son conflicto.

**Aplicación (`bamboo-app`)**
- **R16** `handle_key` pasa cada tecla por el `Sequencer` (con la extensión de selección de H6.2 antes, como hasta ahora): `Action` se ejecuta, `Pending` no hace nada más, `Cancelled` escribe el `replay` en el shell (como lo que se teclea: vuelve la vista al final y borra la selección) y sigue con R7, `Unbound` va a `encode`.
- **R17** `about_to_wait` despierta en el plazo del `Sequencer` junto con el parpadeo y la recarga; al cumplirse, `expire` y escribe los bytes. Sin secuencia pendiente no hay plazo ni temporizador.
- **R18** **Indicador.** Mientras haya una secuencia pendiente, el título de la ventana añade `· ctrl+a …` al título que ya tiene (el de los avisos de la configuración, si los hay); al acabar la secuencia vuelve al título anterior. El título se toca solo cuando cambia. *Sustituido en [H7.8](../H7.8-on-screen-notices/spec.md): el indicador es el aviso de abajo a la derecha y el título ya no muestra la secuencia.*
- **R19** Al perder el foco la ventana y al aplicar una recarga que cambia la tabla (`Changes.keybinds`) se llama a `cancel()` y se restaura el título.

**Memoria y documentación**
- **R20** El trie se construye una vez por recarga y se comparte con `Arc`. Una pulsación sin secuencia pendiente no asigna memoria; con una pendiente, solo guarda sus pasos y sus bytes (un par de `Vec` pequeños). `Keybinds::heap_bytes` cuenta el trie entero y la tabla de por defecto sigue por debajo de 4 KiB.
- **R21** Se actualizan `atajos.md` (la sintaxis de las secuencias, el plazo, el indicador, qué pasa al cancelar, `escape`), `configuracion.md`, `docs/ejemplos/bamboo.conf` y `memoria.md`.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La espera máxima es `keybind-sequence-timeout` | R8, R13, R14, R17 | Tests de `bamboo-input`: `expire` antes y después del plazo, el paso renueva el plazo, `0` sin plazo. Tests de `bamboo-config`: la clave (unidades, rango, errores, `+show-config`, plantilla, recarga). Tests de `bamboo-app`: `Settings` y `Changes` | Cumplido |
| Un indicador visual muestra que hay una secuencia pendiente | R12, R18 | Tests: `pending_text`; la función del título con y sin avisos de la configuración. Manual: pulsar el líder y ver el título | Cumplido |
| Una tecla que no completa la secuencia cancela y se envía al PTY según corresponda | R7, R9, R10, R16 | Tests de `bamboo-input`: `Cancelled` con el `replay` en orden de una y de dos teclas pendientes, la tecla que rompe se procesa de nuevo (atajo, otra secuencia, tecla normal), `escape` sin y con atajo, teclas sin bytes | Cumplido |
| Sintaxis y tabla | R1 a R6 | Tests de `bamboo-input`: ida y vuelta de la forma canónica con pasos; pasos vacíos y erróneos; el trie (acción o prefijo, no ambos), `Bind`, `Unbind` de hoja y de prefijo con poda, `clear`, `lookup` con la pantalla alternativa; una secuencia sobre un atajo de por defecto | Cumplido |
| Conflictos | R15 | Tests de `bamboo-config`: igual con otra acción, prefijo en los dos sentidos, a través de `include`; sin aviso con la misma acción, tras `unbind` y tras `clear` | Cumplido |
| Foco y recarga | R11, R19 | Tests de `bamboo-input` de `cancel()`; test de `Settings`: `Changes.keybinds` con una secuencia nueva | Cumplido |
| Se ve en la ventana real | R16 a R19 | Manual: `keybind = ctrl+a>c=copy`, `ctrl+a` y `c`; `ctrl+a` y esperar (llega `^A`); `ctrl+a` y `x` (llegan `^A` y `x`); `ctrl+a` y `escape` (no llega nada); el indicador del título; guardar el `.conf` con una secuencia pendiente | Cumplido |
| Memoria | R20 | Test de `heap_bytes` de los defaults y de un trie con secuencias | Cumplido |
| Documentación | R21 | `atajos.md`, `configuracion.md`, `bamboo.conf`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

Los tests de H7.2 que fijaban que una secuencia se ignora (`ctrl+a>c=new_tab` da `Ok(None)` y `ctrl+a>nonsense=whatever` también) se actualizan: la primera se sigue ignorando, pero la segunda es un error de tecla.

## Decisiones (aprobadas)
1. **El indicador es el título de la ventana** (R18), no algo dibujado en la rejilla. Dibujar encima del terminal obliga a tocar el renderer (cada fila se compone con sus ligaduras, su selección y su daño), para un texto que dura un segundo. El título no cuesta nada y se ve en la barra. A cambio es menos llamativo. **Aprobada**: el aviso dentro de la ventana es la historia [H7.8](../../historias/incremento-07-atajos.md#h78-avisos-en-pantalla), que reemplazará al título como indicador.
2. **Cancelar no pierde teclas** (R7, R8): al cancelar o vencer el plazo, las teclas pendientes se escriben en el shell (`ctrl+a` llega como `^A`) y la tecla que rompió se procesa de nuevo. La alternativa de tmux (tragarse el líder) deja al usuario sin saber qué pasó con lo que tecleó. La excepción es `escape` (R9), que aborta sin enviar nada.
3. **`keybind-sequence-timeout = 0` es «sin plazo»** (R13), no «sin esperar». Con «sin esperar» las secuencias no podrían funcionar, y el valor sirve para quien prefiere no depender del reloj; `escape` siempre cancela. El máximo es `60s`. Las unidades son `ms` y `s`.
4. **Un nodo es una acción o un prefijo** (R3, R4, R15): la última línea gana y se avisa. `unbind` de un prefijo quita toda la secuencia que cuelga de él. La alternativa (un atajo que además es prefijo, con la acción lanzada al vencer el plazo) retrasa cada pulsación de ese atajo y complica el comportamiento sin que nadie lo pida.
5. **Perder el foco o recargar una tabla distinta cancela sin enviar nada** (R11, R19): lo que se tecleó antes de salir de la ventana no debe llegar a un shell que ya no se está mirando, y tras una recarga el prefijo puede no existir.
6. **Todos los pasos se validan** (R1), también los de las líneas que hoy se ignoran. Es un cambio sobre H7.2: `ctrl+a>nonsense=…` pasa de ignorarse a avisar.
7. **La rama sale de `main`**: H7.2 ya está fusionada y no hizo falta apilar los PR.
