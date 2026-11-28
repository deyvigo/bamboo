# Spec H12.1 — Latencia

Historia: [incremento-12-release.md](../../historias/incremento-12-release.md#h121-latencia)

**Estado: Verificada**

## Alcance
Medir cuánto tarda una tecla en verse y bajarlo si pasa de 10 ms. Hoy nadie lo mide: el camino es tecla → `handle_key` escribe en la PTY → la shell hace el eco → el hilo lector lo analiza y avisa al bucle (`UserEvent::Output`) → `request_redraw` → `redraw` construye el frame y lo presenta (`Fifo`, `desired_maximum_frame_latency = 1`). Esta historia añade dos medidas, una dentro de la app y otra en `bamboo-bench`, registra los números y, con ellos delante, decide si hace falta optimizar algo.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Lo que tarda macOS en mostrar el frame ya entregado (el compositor, hasta un refresco: 16,7 ms a 60 Hz) | No lo controla Bamboo y no se puede medir sin una cámara; se documenta (decisión 1) |
| Lo que tarda la shell en hacer el eco (zsh, sus plugins) | Se mide aparte para no confundirlo con Bamboo (R2) |
| `bamboo-bench` en la CI y su umbral de regresión | [H12.2](../../historias/incremento-12-release.md#h122-presupuesto-de-memoria) |
| `BAMBOO_LOG` | [H12.4](../../historias/incremento-12-release.md#h124-diagnóstico); aquí se usa `RUST_LOG`, que ya existe |
| Throughput (volcar mucho texto) | No lo pide esta historia |

## Requisitos

**Medida en la app (`bamboo-app`)**
- **R1** Cada tecla que escribe en la shell de la pestaña activa (no los atajos, ni la búsqueda, ni renombrar) apunta su instante. Cuando llega la siguiente salida de esa pestaña y se presenta el frame que la contiene, se toma una muestra. Si llega otra tecla antes que el eco, cuenta desde la primera que sigue sin respuesta. Una tecla sin salida en un segundo (una contraseña, un programa que no muestra lo que lee) no es una muestra. Cambiar de pestaña o de espacio descarta lo pendiente. Las teclas incluyen el texto que confirma el IME (H11.5).
- **R2** Cada muestra se parte en dos: **shell** (de la tecla a que llega la salida) y **Bamboo** (de que llega la salida a que `present` entrega el frame). El total es la suma.
- **R3** Las muestras van a un histograma fijo (sin memoria que crezca): cubetas de 0,25 ms hasta 50 ms y una de «más». Con `RUST_LOG=bamboo_app::latency=debug`, cada 200 muestras y al cerrar Bamboo se escribe en el registro la mediana, p95, p99 y el máximo de las tres medidas. Sin ese nivel no se escribe nada y el coste es apuntar dos instantes por tecla.

**`bamboo-bench`**
- **R4** `cargo run -p bamboo-bench --release -- latency` mide, sin ventana, el viaje que Bamboo hace por cada tecla: escribe un carácter en una PTY con `cat` (eco inmediato, sin shell), espera la salida en el hilo lector, la analiza con `Terminal`, construye las instancias de las filas dañadas como en `redraw` (`GridRenderer::prepare`) y las dibuja en una textura sin ventana, esperando a que la GPU termine. Repite 1000 veces y escribe mediana, p95, p99 y máximo. Sin GPU (no hay adaptador) mide hasta `prepare` y lo dice.
- **R5** El resultado se registra en un documento nuevo, `docs/rendimiento.md`, con la máquina, la fecha y la versión, junto con las medidas de R3 en la app real.

**Objetivo**
- **R6** La parte de **Bamboo** (R2) y el viaje de R4 quedan por debajo de 10 ms en p99 en el Mac de desarrollo (Apple M4). Si no, se busca la causa con las medidas y se corrige en esta historia, actualizando la spec con el cambio antes del código. Si ya se cumple, no se toca el camino de dibujo (decisión 4).
- **R9** *Medido* (decisión 7): con `Fifo`, el tramo de Bamboo daba p50 1 ms pero p99 10–15 ms y máximo 23 ms. En todas las muestras lentas el tiempo se iba en esperar el *drawable* (6–16 ms; construir el frame 0,3 ms), porque otro frame se había entregado en ese mismo refresco (2–12 ms antes del eco): `Fifo` solo acepta un frame nuevo por refresco. Se corrige así:
  - **R9.1** La presentación es `Immediate` (en macOS, `displaySyncEnabled = NO`): el frame se entrega al momento y el compositor muestra el último en cada refresco. Si la superficie no la ofrece, `Fifo`.
  - **R9.2** Bamboo limita él mismo los frames a uno por refresco de la pantalla en la que está la ventana (60 Hz si no lo dice): un frame pedido antes se aplaza hasta que toca. Así un volcado de texto sigue sin gastar GPU en frames que no se ven.
  - **R9.3** Salvo que haya una tecla esperando su eco, o la ventana acabe de cambiar de tamaño: entonces se dibuja al momento.
  - **R9.4** El número de *drawables* no cambia (memoria igual).

**Documentación**
- **R7** `rendimiento.md` (cómo medir, los números, qué no se cuenta), `arquitectura.md` (flujo de un frame) y la tabla de specs.

**Memoria**
- **R8** La medida de la app ocupa un tamaño fijo (unos 2 KB de histograma por las tres medidas) y no guarda muestras sueltas.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Menos de 10 ms desde la entrada hasta el frame | R1, R2, R6, R9 | Manual: `RUST_LOG=bamboo_app::latency=debug`, escribir un rato en zsh y en `cat`; el registro da p99 de **Bamboo** < 10 ms. Se anotan los números en `rendimiento.md` | Pasa: tramo Bamboo p99 1,00 ms (antes 10,75 ms), total p99 5,25 ms; volcado, tamaño y parpadeo probados por el usuario |
| `bamboo-bench` mide y registra la latencia | R3–R5, R8 | Tests del histograma (cubetas, percentiles, «más»), de la muestra pendiente (R1: teclas seguidas, salida sin tecla, atajos que no cuentan), del modo de presentación y del límite de frames (R9). `bamboo-bench latency` da p99 < 10 ms y queda en `rendimiento.md` | Pasa: tests y `bamboo-bench` p99 3,1–3,3 ms, en `rendimiento.md` |
| Documentación | R7 | `rendimiento.md`, `arquitectura.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **«Hasta el frame» es hasta que Bamboo entrega el frame a macOS** (`present` devuelve). Después, el compositor lo muestra en el siguiente refresco: hasta 16,7 ms más en una pantalla de 60 Hz, igual para cualquier app con ventana. Eso no se puede medir sin una cámara ni bajar desde Bamboo, y `rendimiento.md` lo explica.
2. **Se separa la shell de Bamboo** (R2): zsh con plugins (autosugerencias, resaltado) puede tardar más de 10 ms en hacer el eco, y eso no es Bamboo. El objetivo se aplica a la parte de Bamboo y al banco con `cat`.
3. **La medida de la app está siempre compilada** y se lee con `RUST_LOG`: cuesta dos `Instant::now()` por tecla y una suma en un array. Así se puede medir en la app de verdad, también en la release. Alternativa: compilarla solo con una *feature*, más limpia pero que obliga a recompilar para medir.
4. **Primero medir, luego optimizar.** No se cambia `Fifo`, el número de *drawables* ni el bucle de eventos a ciegas: `Immediate` u otro *drawable* tienen coste (frames de más, 4,6 MB por *drawable*, ver [memoria.md](../../memoria.md)) y quizá no hacen falta. Si las medidas pasan de 10 ms, la causa y el arreglo se añaden aquí antes de tocar código.
5. **`bamboo-bench latency` dibuja en una textura sin ventana**, como ya hacen los tests de `grid.rs`: entra todo el camino de Bamboo salvo pedir el *drawable* a la ventana y entregarlo, que sí entra en la medida de la app (R2). Usa `GridRenderer` directamente, sin tocar `Renderer`.
6. **La rama sale de `main`** (`feat/latency`).
7. **`Immediate` con un límite propio de un frame por refresco** (R9), aprobado tras medir. Más *drawables* (`desired_maximum_frame_latency = 2`) quitaba la espera en `present` pero no en pantalla: con `Fifo` el frame del eco haría cola tras el anterior y se vería en el mismo refresco que ahora, y costaba 4,6 MB por ventana. Quitar el frame anterior no es fiable: viene de varias fuentes (la salida tardía de zsh, el parpadeo).
