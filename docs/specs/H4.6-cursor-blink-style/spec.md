# Spec H4.6 — Estilo del parpadeo del cursor

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h46-estilo-del-parpadeo-del-cursor)

**Estado: Verificada**

## Alcance
Una clave nueva del `.conf`, `cursor-blink-style`, elige cómo parpadea el cursor: `blink` (se enciende y se apaga, como hasta ahora) o `expand` (se encoge hasta desaparecer desde su centro y vuelve a crecer, como en VS Code). Los dos estilos ya existen desde H2.4, donde el estilo es una constante; esta historia solo la lee del archivo. Se aplica en caliente (H4.2).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Duración y curva de la transición configurables | Más adelante |
| Parpadeo suave con desvanecimiento (*smooth*) | Más adelante: necesita color con transparencia en el cursor |
| `cursor-blink-timeout` (dejar de parpadear tras un rato sin actividad) | Más adelante; la constante `BLINK_TIMEOUT` ya lo anota |
| Que un programa cambie el estilo con una secuencia de escape | No existe una secuencia estándar; `DECSCUSR` cambia la forma y si parpadea, no el estilo |

## Requisitos
- **R1** `cursor-blink-style` acepta `blink` o `expand`, con `blink` por defecto. Cualquier otro valor se avisa (``expects blink or expand``) y la clave queda en su defecto, como el resto de las claves de lista (`cursor-style`).
- **R2** La clave está en la tabla de claves: sale en `bamboo +show-config`, en la plantilla de `--default` (con «se aplica al guardar») y se puede poner en un tema o en un archivo incluido. Si estaba en la lista de claves ignoradas sin aviso, sale de ella.
- **R3** Con `blink` todo es exactamente como hoy. Con `expand` cada cambio de fase dura la transición de 150 ms de H2.4 (R2 a R7 de esa spec), sin cambios.
- **R4** El estilo se lee al arrancar y en cada recarga. Cambiarlo en caliente deja el cursor a tamaño completo y reinicia el parpadeo (como una pulsación de tecla), cambia el tiempo de la transición y reescribe solo el buffer del cursor: no se reconstruye ninguna fila ni el atlas de glifos.
- **R5** El estilo no cambia *si* el cursor parpadea: con `cursor-blink = false`, con el cursor oculto, sin foco o con un cursor fijo pedido por un programa (`DECSCUSR`) no hay parpadeo ni animación, sea cual sea el estilo.
- **R6** La clave no cambia la memoria. La CPU con `expand` y el cursor parpadeando es la de H2.4 (≈ 3,2 % de un núcleo frente a ≈ 0,3 % de `blink`), y la documentación lo dice.
- **R7** `configuracion.md` documenta la clave y lo que cuesta `expand`, y `docs/ejemplos/bamboo.conf` sigue leyéndose sin avisos.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La clave se valida y sale en la plantilla | R1, R2 | Tests de `bamboo-config`: `blink`, `expand`, el defecto, el valor inválido con su mensaje, `key =` que lo restablece, `+show-config` y la plantilla | Pasa (tests de `bamboo-config`: valores, defecto, mensaje, `key =`, `+show-config` y plantilla) |
| El estilo llega a la aplicación | R3, R4 | Tests de `Settings`: sale del archivo y `diff` marca solo `blink_style` | Pasa (tests de `Settings`: sale del archivo, `diff` marca solo `blink_style` y no toca `cursor_style`) |
| Con `blink` no cambia nada | R3 | Los tests de H2.2 y H2.4 siguen pasando sin tocarlos | Pasa (los tests de H2.2 y H2.4 siguen pasando sin tocarlos; `expand` a tamaño completo es idéntico a `blink`) |
| Cambiarlo en caliente toca solo el cursor | R4 | Test del renderer: tras `set_blink_style` el siguiente frame no reconstruye filas, no toca el atlas y reescribe una vez el buffer del cursor; test de `apply_settings`/`Blink` del tiempo de la transición según el estilo | Pasa (test del renderer con la GPU y test de `Blink::set_transition`; tres recargas en la app real) |
| Sin parpadeo no hay animación | R5 | Test: con `cursor-blink = false` y con `expand` no hay transición ni plazo del temporizador | Pasa (test: un cursor fijo no tiene plazo de temporizador con `expand`) |
| Se ve en la ventana real | R3, R4 | Manual: con `cursor-blink-style = expand` el cursor se encoge y crece; cambiar a `blink` y volver en caliente | Pasa (probado por el usuario en su ventana real) |
| Documentación y memoria | R6, R7 | `configuracion.md`, el ejemplo y `footprint` con `expand` sin cambios respecto a H2.4 | Pasa (`configuracion.md`, el ejemplo y `memoria.md`: 78,3 a 78,4 MB en los dos estilos) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **El nombre es `cursor-blink-style`.** Es el que ya anotaron la spec de H2.4 y los comentarios del código, y es el de Ghostty para esto (aunque allí tiene otros valores).
2. **Solo dos valores, `blink` y `expand`.** Sin duración ni curva configurables por ahora.
3. **El defecto sigue siendo `blink`.** `expand` cuesta unas diez veces más de CPU mientras parpadea (≈ 3,2 % de un núcleo), así que es una elección del usuario.
4. **Un programa no puede cambiar el estilo.** `DECSCUSR` sigue cambiando la forma y si parpadea; el estilo es solo del archivo, como `cursor-style` y `cursor-blink` son el valor por defecto.
5. **Al cambiarlo en caliente el cursor se reinicia a tamaño completo,** como con una pulsación, para no dejar una transición a medias con el tiempo del otro estilo.
