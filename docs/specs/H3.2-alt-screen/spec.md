# Spec H3.2 — Pantalla alternativa

Historia: [incremento-03-pantalla-completa.md](../../historias/incremento-03-pantalla-completa.md#h32-pantalla-alternativa)

**Estado: Verificada**

## Alcance
Las aplicaciones a pantalla completa (`vim`, `less`, `man`, `htop`) piden una segunda pantalla con `?1049`, `?1047` o `?47`, dibujan en ella y al salir devuelven la pantalla de la shell tal como estaba. `Terminal` guarda esa segunda pantalla solo mientras se usa: se asigna al entrar y se libera al salir.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Que la rueda del ratón mueva el cursor con flechas en la pantalla alternativa, y el reporte de ratón | H3.4 |
| Desactivar el cambio de pantalla (`?1046`) | Más adelante |
| Conservar el contenido de la pantalla alternativa entre una salida y la siguiente entrada (`?47` y `?1047` lo hacen en xterm) | No se hace (decisión 1) |
| Historial (*scrollback*) y reflow de la pantalla principal | Incremento 6 |
| Mostrar en la interfaz que hay una pantalla alternativa | No hace falta |

## Requisitos
- **R1** `CSI ? 1049 h` entra en la pantalla alternativa: guarda el cursor de la pantalla principal como `ESC 7` (posición, estilo, espera de ajuste y DECOM), cambia a una pantalla en blanco del mismo tamaño y deja el cursor donde estaba. `CSI ? 1049 l` sale: descarta la alternativa, vuelve a la principal con su contenido intacto y restaura el cursor guardado como `ESC 8`.
- **R2** `CSI ? 1047 h` y `CSI ? 47 h` entran en una pantalla alternativa en blanco sin guardar el cursor. `CSI ? 1047 l` y `CSI ? 47 l` salen y vuelven a la principal con su contenido intacto, sin restaurar el cursor: queda en la posición que tenía, recortada a la pantalla.
- **R3** `CSI ? 1048 h` y `CSI ? 1048 l` guardan y restauran el cursor como `ESC 7` y `ESC 8`, en la pantalla en la que se esté.
- **R4** La pantalla alternativa es en blanco cada vez que se entra, y se asigna al entrar y se libera al salir: `Terminal` guarda como mucho una rejilla extra, y repetir entradas y salidas no hace crecer la memoria.
- **R5** Cada pantalla tiene su propio cursor guardado. Un `ESC 7` dentro de la alternativa no pisa el que guardó `?1049`, y al salir se restaura el de la principal.
- **R6** Entrar estando en la alternativa, o salir estando en la principal, se ignora por completo: no guarda ni restaura nada.
- **R7** Entrar y salir dejan la región de scroll en toda la pantalla y desactivan DECOM (con `?1049 l`, DECOM vuelve al valor guardado), y anulan una espera de ajuste de línea. El estilo del lápiz, la forma del cursor y su visibilidad no cambian.
- **R8** Al redimensionar con la pantalla alternativa activa se redimensionan las dos pantallas, sin reflow; el cursor guardado de la principal se recorta como siempre.
- **R9** `ESC c` descarta la pantalla alternativa, si la hay, y vuelve a la principal, que se borra.
- **R10** Cada cambio de pantalla daña todas las filas, para que se redibujen. `Terminal` expone si la pantalla alternativa está activa.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `?1049` entra y sale sin perder la principal ni el cursor | R1, R7 | Tests de `bamboo-term`: contenido de la principal intacto tras dibujar en la alternativa, cursor, estilo, DECOM y espera de ajuste restaurados, región restablecida | Pasa (tests de `bamboo-term`) |
| `?1047`, `?47` y `?1048` | R2, R3 | Tests de `bamboo-term`: entran y salen sin tocar el cursor guardado; `?1048` guarda y restaura | Pasa (tests de `bamboo-term`) |
| Cada entrada es una pantalla en blanco | R4 | Test de `bamboo-term`: lo dibujado en una entrada no aparece en la siguiente | Pasa (test de `bamboo-term`) |
| Cursor guardado por pantalla | R5 | Test de `bamboo-term`: `ESC 7` dentro de la alternativa no cambia lo que restaura `?1049 l` | Pasa (tests de `bamboo-term`; falla si se comparte el cursor guardado) |
| Entradas y salidas repetidas | R6 | Tests de `bamboo-term`: entrar dos veces o salir sin haber entrado no cambian nada | Pasa (test de `bamboo-term`) |
| Redimensionar y reiniciar | R8, R9 | Tests de `bamboo-term`: redimensionar con la alternativa activa y salir, y `ESC c` | Pasa (tests de `bamboo-term`, incluido reducir con el cursor guardado en una fila que desaparecería) |
| Redibujado | R10 | Test de `bamboo-term` sobre `damaged_rows` y sobre `alternate_screen()` | Pasa (tests de `bamboo-term`) |
| La pantalla alternativa se libera al salir | R4 | Test de `dhat`: la memoria viva sube en una rejilla al entrar, vuelve al valor anterior al salir, y 1 000 ciclos no la hacen crecer | Pasa (test de `dhat`: entrar suma una rejilla de 60×200, salir devuelve la memoria y 1 000 ciclos no la hacen crecer; falla si se fuga la rejilla) |
| Se ve en la ventana real | R1, R2 | `scripts/alt-screen.sh`, y `less`, `man` y `vim` en Bamboo: al salir vuelve la shell tal como estaba | Pasa (comprobado por el usuario con `scripts/alt-screen.sh` y `less`: al salir con `q` vuelve la shell con su estado anterior) |
| Memoria con `vim` | R4 | `footprint` con `vim` abierto y tras cerrarlo, registrado en [memoria.md](../../memoria.md) | Pasa (registrado en memoria.md con `less` en lugar de `vim`: 78 MB con foco y 36 MB sin foco; pico de 126 MB sin explicar) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones tomadas
Aprobadas por el usuario junto con la spec.

1. **La pantalla alternativa no conserva su contenido entre una salida y la siguiente entrada (R4).** En xterm, `?47` y `?1047` la conservan; `?1049`, el que usan `vim`, `less` y `man`, la entrega en blanco. Conservarla obliga a mantener la rejilla reservada siempre, o sea unos 15 KB con una ventana de 24×80 y mucho más con una ventana grande. Liberarla cumple la historia ("se asigna al entrar y se libera al salir"), y casi nadie usa `?47` hoy.
2. **El cursor guardado es uno por pantalla (R5).** Es lo que hace xterm. Con uno solo, una aplicación que use `ESC 7` dentro de la pantalla alternativa cambiaría el cursor al que vuelve la shell.
3. **Entrar y salir reinician la región de scroll y DECOM (R7).** Una aplicación que se cierre sin limpiar su región dejaría la shell con la pantalla partida. xterm no lo hace por sí mismo y confía en que la aplicación limpie, pero reiniciarlo es inofensivo y evita un caso feo.
4. **`?1048` entra en esta historia (R3).** No está en la historia, pero es la mitad de `?1049` y cuesta dos líneas.
