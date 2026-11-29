# Spec H12.2 — Presupuesto de memoria

Historia: [incremento-12-release.md](../../historias/incremento-12-release.md#h122-presupuesto-de-memoria)

**Estado: Verificada**

## Alcance
Cerrar el presupuesto de [memoria.md](../../memoria.md) para la v0.1: medir todos sus escenarios con la versión actual (tras H12.1, que cambió la presentación a `Immediate`), corregir lo que no cumpla, dejar en la CI una medida automática de memoria que falle con una regresión de más del 10 %, comprobar que no hay fugas y decidir el asignador. Hoy hay dos excepciones aceptadas que esta historia revisa: el parpadeo con foco (74–80 MB, H2.2) y abrir y cerrar pestañas (+13,5 % en la lectura baja, H8.2).

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Medir dentro de `Bamboo.app` firmada | [H12.3](../../historias/incremento-12-release.md#h123-instalación); aquí se mide el binario `release`, que es el mismo código |
| Medir la ventana real en la CI | La CI no tiene pantalla fiable: la medida automática es sin ventana (decisión 2); la ventana se mide a mano |
| Cerrar la ventana sin salir y soltar la GPU | [H12.5](../../historias/incremento-12-release.md#h125-comportamiento-de-ventana-en-macos) |

## Requisitos

**Medida sin ventana (`bamboo-bench memory`)**
- **R1** `bamboo-bench memory` mide el `phys_footprint` del propio proceso (lo que da `footprint`) en estas fases, sin ventana ni GPU, con sesiones reales (`Terminal` y PTY con `/bin/cat`):
  1. **base**: el proceso sin sesiones;
  2. **1 sesión**, con historial vacío;
  3. **+50 sesiones** inactivas, con historial vacío: coste por sesión;
  4. **historial**: 10 000 líneas × 200 columnas en una sesión: coste del historial;
  5. **abrir y cerrar 100 sesiones**, tres rondas: el final frente a la fase 2.
  
  Escribe una línea por fase, con los MB y la diferencia. Cada fase corre en un proceso propio (`bamboo-bench memory-phase <fase>`): medidas en el mismo proceso variaban hasta un 11 % porque una fase reutilizaba la memoria que otra había liberado.
- **R2** Con `--check <archivo>`, compara cada fase con una línea base guardada en el repositorio (`crates/bamboo-bench/memory-baseline.txt`) y termina con error si alguna supera la base en más de un 10 %. `--write <archivo>` la escribe. La base se toma de la CI (decisión 2).
- **R3** La CI ejecuta `bamboo-bench memory --check` en `release` en cada push y PR.

**Fugas**
- **R4** La CI ejecuta el banco bajo `leaks --atExit` (la herramienta de Instruments en la línea de órdenes) y falla si encuentra fugas que vengan del código de Bamboo.
- **R5** Un test de `dhat` abre y cierra terminales con historial comprimido, pantalla alternativa, enlaces y búsqueda, y comprueba que el heap vuelve exactamente al punto de partida.
- **R6** Manual: `leaks <pid>` sobre la app real tras abrir y cerrar 50 pestañas y varios espacios. Las 288 fugas de H8.2 se atribuyen (con `MallocStackLogging`): las de Bamboo se arreglan; las de macOS se documentan.

**Presupuesto en la app real (manual, `scripts/script-fp.sh`)**
- **R7** Se mide en `release`, con y sin foco: arranque (1 pestaña), 50 pestañas, 10 000 × 200 de historial y abrir y cerrar 100 pestañas. Lo que no cumpla se corrige o, si no tiene arreglo, queda como excepción explicada y aprobada.
- **R8** ~~Al cerrar pestañas, pedir al asignador que devuelva la memoria libre (`malloc_zone_pressure_relief`)~~. *Medido y descartado*: en macOS 26 devuelve 0 bytes, sobre la zona por defecto y sobre todas. Tras abrir y cerrar 100 sesiones tres veces, el proceso pasa de 1,67 a ~17 MB, pero `leaks` no encuentra fugas y el heap vivo vuelve a 84 KB: son regiones de `MALLOC_SMALL` vacías que el asignador conserva sucias tras el pico (15,8 → 19,9 → 20,7 MB en tres rondas en el mismo proceso: converge, no crece sin fin). Poner el buffer de lectura de 64 KB en la pila del hilo lector bajaba a 15,7 MB pero subía el coste en reposo de cada sesión de 0,12 a 0,18 MB; descartado.
- **R9** El parpadeo con foco (decisión 5) se vuelve a medir con `Immediate`; si sigue reteniendo ~40 MB de memoria gráfica, se dedica un tiempo acotado a buscar la causa antes de mantener la excepción. *Medido*: 82 MB con foco y 40 MB sin foco, la misma diferencia que en H2.2 (43 MB de memoria gráfica). Mantenerla retenida basta con presentar un frame mínimo; el arreglo es no presentar frames para parpadear (decisión 7).

**Asignador**
- **R10** Se compara `mimalloc` con el del sistema en `bamboo-bench memory` (`--features mimalloc`). Se elige el de menor huella sostenida y la decisión se documenta en `memoria.md` con los números (decisión 3). *Medido*: `mimalloc` pierde en todo (base 2,03 frente a 1,55 MB; por sesión 0,19 frente a 0,12 MB; abrir y cerrar 31–36 frente a 21–22 MB en el mismo proceso, porque conserva los heaps de los hilos que terminan): **se queda el del sistema** y no hace falta medirlo en la app.

**Documentación**
- **R11** `memoria.md`: el registro de cada escenario, las excepciones revisadas, el asignador y cómo medir con `bamboo-bench memory`; la historia y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Se cumplen los objetivos de `memoria.md` | R1, R7–R9 | `bamboo-bench memory` y medida manual en la app (`script-fp.sh`), registradas en `memoria.md` | Pasa con dos excepciones aprobadas (parpadeo con foco, abrir y cerrar); números en `memoria.md` |
| `bamboo-bench` en la CI; +10 % de RSS la falla | R2, R3 | Tests de la comparación con la base (por fase, límite del 10 %, archivo mal formado). Comprobación: con la base rebajada a mano, la CI falla | Pasa: tests de la comparación y `--check` con la base rebajada falla; base tomada de la CI (`macos-latest`) y job `memory` en verde |
| Sin fugas en `dhat` ni en Leaks | R4–R6 | Test de `dhat` (R5); `leaks --atExit` en la CI; `leaks` manual en la app | Pasa: `dhat`, `leaks-check.sh` 0 fugas; en la app, 288 de macOS (`AppIntents`), ninguna de Bamboo |
| Decisión documentada sobre el asignador | R10 | Números de las dos variantes en `memoria.md` | Hecho: el del sistema |
| Documentación | R11 | `memoria.md`, historia, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa: fmt, clippy, test y CI en verde (también el job `memory`) |

## Decisiones (aprobadas por el usuario)
1. **Primero medir, luego corregir**, como en H12.1: el cambio a `Immediate` puede haber movido los números. Lo que se corrija se añade a la spec antes del código.
2. **La regresión se mide sin ventana**: la CI de macOS no tiene una GPU ni una pantalla estables, y el `footprint` de la ventana varía entre lecturas (las lecturas baja y alta de H2.2). Sin ventana se mide lo que depende del código de Bamboo (sesiones, historial, PTY), que es lo que puede crecer por error. La base se toma de la propia CI (otra máquina y otro macOS que tu Mac), y se actualiza con `--write` cuando un cambio la mueve a propósito.
3. **El asignador del sistema salvo que `mimalloc` gane con claridad** (más del 10 % en la huella sostenida): `mimalloc` es una dependencia con código C, y ya se depende del de macOS en el resto del proceso (AppKit, Metal).
4. **`malloc_zone_pressure_relief` al cerrar pestañas**: la memoria liberada que el asignador no devuelve explica la mayor parte del +13,5 % de H8.2. Es una función de macOS (`<malloc/malloc.h>`), sin dependencias nuevas; se llama una vez tras cerrar (no en cada frame). Se queda solo si la medida muestra que ayuda.
5. **El parpadeo con foco**: el usuario prefirió que el cursor parpadee siempre (H2.2). Si tras R9 no hay arreglo, la excepción se mantiene y se documenta. No se añade `cursor-blink-timeout` sin pedírtelo.
7. **Excepciones aprobadas tras medir**: el parpadeo con foco (82 MB frente a 40 MB sin foco, igual que antes de `Immediate`) se mantiene, y el arreglo (el cursor con Core Animation) queda como [H12.6](../../historias/incremento-12-release.md#h126-cursor-sin-frames-posterior-a-la-v01), posterior a la v0.1; abrir y cerrar pestañas (+7,5 % sin foco) se acepta porque es el asignador de macOS, sin fugas y sin crecimiento sin fin.
6. **La rama sale de `main`** (`feat/memory-budget`).
