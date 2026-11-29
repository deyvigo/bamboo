# Rendimiento

Mediciones de latencia de Bamboo ([H12.1](specs/H12.1-latency/spec.md)). El objetivo es que el tramo que depende de Bamboo quede por debajo de **10 ms en p99**.

## Qué se mide y qué no

```
tecla ──shell──► salida ──Bamboo──► frame entregado a macOS ──compositor──► pantalla
```

- **shell**: de la tecla a que llega su eco. Depende de la shell y de sus plugins (zsh con autosugerencias o resaltado puede tardar varios ms); no es Bamboo.
- **Bamboo**: de que el bucle de eventos recibe el aviso de salida a que `present` entrega el frame (construcción de instancias, dibujo en la GPU, *drawable*). El análisis en el hilo lector y el despertar del bucle caen en el tramo *shell*; `bamboo-bench` los mide aparte (eco).
- **compositor**: macOS muestra el frame en el siguiente refresco, hasta 16,7 ms más a 60 Hz. Es igual para cualquier app con ventana, no se puede bajar desde Bamboo y medirlo necesita una cámara.

## Cómo medir

**En la app**: con `BAMBOO_LOG=bamboo_app::latency=debug`, Bamboo escribe en el registro, cada 200 teclas y al cerrarse, la mediana, p95, p99 y el máximo de los tramos *shell*, *Bamboo* y el total:

```
BAMBOO_LOG=bamboo_app::latency=debug cargo run --release -p bamboo-app
```

Cuentan las teclas escritas en la shell de la pestaña que se ve (no los atajos, ni la búsqueda, ni renombrar). Una tecla sin eco en un segundo (una contraseña) no cuenta.

**Sin ventana**: `bamboo-bench latency` escribe 1000 caracteres en una PTY con `cat`, espera el eco, lo analiza, construye el frame de 80×24 celdas y lo dibuja en una textura esperando a la GPU:

```
cargo run -p bamboo-bench --release -- latency
```

## Resultados

| Fecha | Versión | Máquina | Medida | p50 | p95 | p99 | Máx. |
|---|---|---|---|---|---|---|---|
| 2026-11-28 | `df21b5a` + H12.1 | MacBook Air M4, macOS 26.6.2, 2560×1664 a 60 Hz | `bamboo-bench`: eco (PTY + análisis) | 0,02 ms | 0,04 ms | 0,05 ms | 0,45 ms |
| 2026-11-28 | `df21b5a` + H12.1 | ídem | `bamboo-bench`: eco + frame (GPU) | 1,3–1,4 ms | 2,2–2,4 ms | 3,1–3,3 ms | 4,9 ms |
| 2026-11-28 | `df21b5a` + H12.1, presentación `Fifo` | ídem | App, zsh: tramo Bamboo (400 teclas) | 1,00 ms | 1,25 ms | 10,75 ms | 23,05 ms |
| 2026-11-28 | `df21b5a` + H12.1, `Immediate` y un frame por refresco | ídem | App, zsh: tramo Bamboo (400 teclas) | 1,00 ms | 1,00 ms | 1,00 ms | 1,07 ms |
| 2026-11-28 | ídem | ídem | App, zsh: shell | 3,50 ms | 4,00 ms | 4,25 ms | 12,31 ms |
| 2026-11-28 | ídem | ídem | App, zsh: total | 4,25 ms | 5,00 ms | 5,25 ms | 13,05 ms |

Los tramos de la app tienen la precisión del histograma (cubetas de 0,25 ms).

## Por qué `Immediate`

Con `Fifo` (vsync), macOS acepta un solo frame nuevo por refresco. Si otro frame había salido en ese refresco (la salida tardía de zsh, el parpadeo del cursor), el del eco esperaba el *drawable* hasta el siguiente: 6–16 ms en el 2–3 % de las teclas. El registro lo mostraba con `slow frame` (cada frame de más de 5 ms se desglosa en espera al redibujo, construcción, *drawable* y `present`).

Ahora la superficie presenta en `Immediate` (`displaySyncEnabled = NO`): el compositor muestra el último frame en cada refresco, sin *tearing* en una ventana. Para no gastar GPU en frames que no se ven, Bamboo limita los frames a uno por refresco de la pantalla de la ventana, salvo el del eco de una tecla y el de un cambio de tamaño, que se dibujan al momento. El número de *drawables* no cambia.
