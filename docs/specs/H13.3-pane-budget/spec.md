# Spec H13.3 — Presupuesto de los paneles

Historia: [incremento-13-paneles.md](../../historias/incremento-13-paneles.md#h133-presupuesto)

**Estado: Verificada**

## Alcance
Medir lo que cuesta cada panel (su sesión y sus buffers de render), comprobar que no pasa de 2 MB, que los paneles que no se ven no tienen buffers de render y que abrir y cerrar paneles una y otra vez no hace crecer la memoria. Se mide con `bamboo-bench memory`, dibujando los paneles en una textura como `bamboo-bench latency`, y a mano en la app.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Soltar la memoria que el asignador de macOS conserva tras cerrar | Medido y descartado en [H12.2](../H12.2-memory-budget/spec.md) (R8) |
| Bajar el coste de una sesión (PTY, hilos, `Terminal`) | Ya está en 0,12 MB ([memoria.md](../../memoria.md)); solo se corrige si un panel pasa de 2 MB |

## Requisitos

**Medida sin ventana (`bamboo-bench memory`, `bamboo-render`)**
- **R1** `OffscreenGrid` dibuja varios paneles: recibe sus `PaneLayout` y el panel con foco, y en cada frame prepara el terminal de cada uno y los dibuja todos en la textura, como el renderer de la ventana.
- **R2** Fase nueva **`per-pane`**: una ventana de 50 × 200 celdas con un panel (su sesión con `cat` y sus buffers) dibujado; después se divide en 8 paneles de 25 × 50 (7 sesiones nuevas y la primera con su tamaño nuevo), se dibuja un frame y se mide. El valor es lo que añade cada uno de los 7 paneles nuevos; la fase falla si pasa de 2 MB.
- **R3** Fase nueva **`pane-open-close`**: con un panel dibujado, tres rondas de 30 ciclos; cada ciclo abre 7 paneles, dibuja un frame, los cierra y dibuja otro. Se mide al acabar la primera ronda y la tercera. El valor es la medida de la tercera; la fase falla si supera a la de la primera en más de un 10 % (decisión 2).
- **R4** Las dos fases no van a la línea base: cada una comprueba su propio límite (R2, R3), así que fallan igual en local y en la CI si la CI tiene GPU (decisión 4). Sin GPU dicen que se saltan.

**Paneles que no se ven**
- **R5** Los paneles de una pestaña que deja de verse sueltan sus buffers de render (instancias, cursor), y los de la que se muestra se crean; cerrar un panel suelta los suyos. Ya lo hace H13.1; se comprueba con un test del renderer que cuenta las vistas antes y después de cambiar de pestaña.

**Presupuesto en la app real (manual, `scripts/script-fp.sh`)**
- **R6** En `release`, sin foco y con foco: 1 panel, 4 paneles, 8 paneles y otra vez 1 tras abrir y cerrar paneles varias veces. Cada panel de más ≤ 2 MB; lo que no cumpla se corrige o queda como excepción explicada y aprobada.

**Documentación**
- **R7** `memoria.md` (los números de las fases y de la app), la historia y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Cada panel adicional ≤ 2 MB | R1, R2, R6 | Fase `per-pane` de `bamboo-bench memory`; medida manual en la app, en `memoria.md` | Pasa: 0,11 MB por panel en el banco; ≈ 0,14 MB en la app (57 → 58 MB sin foco y 99 → 100 MB con foco de 1 a 8 paneles) |
| Los paneles no visibles no mantienen buffers de render | R5 | Test del renderer: cambiar de pestaña suelta las vistas de la anterior; cerrar un panel suelta las suyas | Pasa |
| Abrir y cerrar paneles no hace crecer la memoria | R3, R4 | Fase `pane-open-close` (la tercera ronda dentro del 10 % de la primera); en la CI si tiene GPU | Pasa: +0,1 % de la primera ronda a la tercera y 0 fugas en el banco; en la app, 1 MB de más tras abrir y cerrar (el asignador), sin crecer con el uso |
| Documentación | R7 | Archivos citados | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Medir con GPU en el banco y a mano en la app.** Un panel es una sesión (0,12 MB sin ventana) más sus buffers en la GPU (20 bytes por celda: unos 200 KB a 50 × 200), y solo se ven los dos juntos dibujando. El banco dibuja en una textura, sin ventana; si la CI no tiene GPU, esas fases se saltan allí y quedan la medida local y la de la app.
2. **Abrir y cerrar no crece ronda tras ronda**, en lugar de volver al punto de partida: el asignador de macOS conserva la memoria liberada tras el primer pico (`open-close` de H12.2 pasa de 1,6 a 17,6 MB sin fugas). Lo que se vigila es que no crezca sin fin.
3. **La rama sale de `main`** (`feat/pane-budget`).
4. **Límites propios en lugar de la línea base** (*ajustado al medir*): en cinco ejecuciones, `per-pane` dio de 0,107 a 0,120 MB y lo que queda tras abrir y cerrar, de 0,75 a 0,92 MB; un 10 % sobre valores tan pequeños falla por ruido. Las cifras absolutas llevan además unos 120 MB del dispositivo de la GPU, que en la CI es otro. Por eso cada fase comprueba el límite de la historia: 2 MB por panel y no crecer más de un 10 % de la primera ronda a la tercera.
