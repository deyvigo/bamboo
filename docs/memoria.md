# Memoria

uTrr tiene como requisito transversal usar poca RAM. Este documento fija el presupuesto, las técnicas y el registro de mediciones.

## Presupuesto

Medido como RSS en macOS con `footprint`:

| Escenario | Objetivo |
|---|---|
| Arranque, 1 ventana, 1 pestaña, historial vacío | ≤ 40 MB |
| Cada pestaña adicional inactiva, historial vacío | ≤ 2 MB |
| 10 000 líneas × 200 columnas de historial | ≤ 8 MB por sesión |
| Abrir y cerrar 100 pestañas | RSS final = inicial ±5 % |

Una regresión de RSS superior al 10 % falla la integración continua.

## Técnicas por componente

| Componente | Técnica |
|---|---|
| Celdas | `Cell` de **8 bytes**: `char` (4 B) + índice de estilo `u16` + flags `u16`. Los estilos (colores, subrayado) se internan en una tabla por sesión y no se guardan en cada celda. |
| Hipervínculos y grafemas compuestos | Tabla lateral indexada; solo ocupa memoria si se usan. |
| Historial (scrollback) | Ring buffer que **crece bajo demanda** (no se reserva `scrollback-lines` al inicio). Los blancos finales de cada fila no se guardan. Los bloques antiguos se comprimen con LZ4 y se descomprimen al hacer scroll hasta ellos. Tope explícito con `scrollback-limit`. |
| Pantalla alternativa | Se asigna al entrar en el modo y se libera al salir. |
| Atlas de glifos | Empieza pequeño y crece por páginas; LRU; atlas de color solo si hay emoji; sin copia en RAM tras subirlo a la GPU. |
| Fuentes | Archivos mapeados con `mmap` en lugar de leídos a memoria; fuentes de fallback cargadas de forma perezosa; un único `FontCache` compartido por todas las pestañas. |
| Caché de shaping | Acotada por número de entradas (LRU). |
| Pestañas inactivas | Sin buffers de render ni instancias GPU; solo conservan su grid. Los buffers de instancias se reutilizan entre frames. |
| Lectura del PTY | Buffer fijo reutilizable de 64 KB por sesión; sin asignaciones nuevas por lectura. |
| Hilos | Un hilo lector por PTY con pila de 256 KB; sin runtime async. |
| Asignador | Comparar `mimalloc` con el del sistema usando `utrr-bench`; elegir el de menor huella sostenida. |
| Binario | `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, `opt-level = 3`; features mínimas de `wgpu` (solo Metal en macOS). |

## Cómo medir

- `dhat`: perfil de asignaciones en los tests del grid y del historial.
- `cargo bloat`: tamaño del binario por crate y función.
- Instruments (Allocations / Leaks) en macOS.
- `footprint <pid>`: RSS del proceso en ejecución.
- `utrr-bench`: abre N pestañas, vuelca M líneas, cierra todo y reporta el RSS en cada fase.

## Registro de RSS por incremento

Se completa al cerrar cada incremento.

| Incremento | Escenario | Objetivo | Medido |
|---|---|---|---|
| 0 | Ventana vacía | ≤ 32 MB | 31 MB |
| 1 | 1 sesión | ≤ 35 MB | — |
| 2 | 1 sesión con colores y estilos | ≤ 35 MB | 30 MB |
| 2 (H2.2) | 1 sesión, ventana enfocada y cursor parpadeando | ≤ 35 MB | 74 MB (excepción aceptada; ≈ 30 MB sin foco) |
| 3 | `vim` abierto y cerrado | vuelve al nivel previo | 32 MB antes, 109 MB con `vim` y la rueda, 75 MB tras cerrarlo (no vuelve a 32 MB; ver H3.4) |
| 5 (H5.1) | Con ligaduras (FantasqueSansM Nerd Font), ventana enfocada y cursor parpadeando | ≤ 40 MB | 73 MB al arrancar y 30 MB en la segunda lectura (pico 115 MB); ver las notas |
| 5 (H5.3) | Con ligaduras, Nerd Font y emoji, ventana enfocada y cursor parpadeando | ≤ 40 MB | 38 MB en la lectura baja y 80 MB en la alta (34 y 76 MB con la terminal recién abierta); ver las notas |
| 5 (H5.5) | Con `line-height = 1.5`, ventana enfocada y cursor parpadeando | ≤ 40 MB | 33 MB en la lectura baja y 77 MB en la alta (pico 124 MB); ver las notas |
| 6 | 10 000 líneas × 200 col | ≤ 8 MB de historial | — |
| 8 | 100 pestañas abiertas y cerradas | ±5 % del inicial | — |
| 12 | 50 pestañas en `uTrr.app` | presupuesto completo | — |

**Notas de medición**
- **Incremento 0**: `footprint` con la ventana en reposo, macOS en Apple M4, ventana de 960×600 lógicos a factor 2.0 (superficie de 1920×1200). Desglose aproximado: 9,3 MB del *drawable* (crece con el tamaño de ventana), 10 MB de `malloc` de la inicialización de wgpu/Metal y el resto de AppKit y del sistema. El objetivo inicial (≤ 25 MB) era una estimación anterior a medir; se subió a ≤ 32 MB. El presupuesto global de arranque (≤ 40 MB) no cambia. `MemoryHints::MemoryUsage` no varió el resultado.
- **Incremento 1 (H1.2)**: con el texto dibujado, 26–31 MB de `footprint` tras una ráfaga de 3000 líneas (ventana de 1392×816). El `IOSurface` (4,6 MB por *drawable*) explica la variación: `desired_maximum_frame_latency = 1` evita el tercer *drawable*, que con latencia 2 llevaba el total a 36 MB.
- **Incremento 1 (H1.4)**: con el hilo de espera del hijo y la sesión completa, 31 MB de `footprint` con la ventana por defecto y CPU en reposo 0,0 % (el hilo bloquea en `wait`, sin *polling*). Dentro del objetivo de 35 MB.
- **Incremento 1 (H1.3), ventana maximizada**: 82–88 MB de `footprint` (unos 58 MB de `IOSurface`, la superficie a resolución Retina) y un pico de 171–173 MB mientras se arrastra el borde, porque cada cambio de tamaño reasigna los *drawables*. Es el valor esperado con dos *drawables* (el mínimo): crece con los píxeles de la ventana. El objetivo de 35 MB es solo para la ventana por defecto (26–31 MB). Si llega a ser un problema, revisar en el incremento 5 (por ejemplo, dibujar a menor resolución).
- **Incremento 1**: el objetivo de ≤ 35 MB deja unos 4 MB sobre la base del incremento 0; hay que vigilarlo al añadir la sesión, el grid y el hilo lector.
- **Incremento 2 (H2.1)**: compilación `release`, `footprint` con la ventana pequeña tras ejecutar `scripts/colors.sh` y `ls --color`: 30 MB (`MALLOC_SMALL` 12 MB, `IOSurface` 9 MB). El `IOSurface` crece con el tamaño de la ventana, como en el incremento 0. `phys_footprint_peak` marca 110 MB, un pico transitorio que no se ha investigado. La tabla de estilos se verifica con `dhat` (`crates/utrr-term/tests/style_table_memory.rs`): 100 000 líneas más con los mismos estilos dejan el heap vivo idéntico, y el test falla si se desactiva la deduplicación.
- **Incremento 2 (H2.2)**: el cursor parpadea presentando un frame cada 530 ms, y eso mantiene residente memoria de trabajo del driver de la GPU. Medido en `release`, ventana en reposo, sesión de 30 s: con la primera versión (se subía la celda del cursor en cada cambio) 109 MB y ≈ 0,37 % de CPU; una sola `queue.write_buffer` de 20 bytes por frame costaba unos 36 MB. La versión final dibuja el cursor como un segundo `draw` y alternar la fase no escribe nada: **74–75 MB con la ventana enfocada y el cursor parpadeando**, y ≈ 30 MB sin foco o con el cursor fijo. Ghostty muestra una diferencia parecida al perder el foco (319 → 275 MB, medido por el usuario). **Excepción aceptada al presupuesto**: un prototipo que detenía el parpadeo a los 10 s sin actividad devolvía el `footprint` a 29–32 MB (medido también en la ventana real del usuario), pero el usuario prefiere que el cursor parpadee siempre. El plazo podría volver como `cursor-blink-timeout` (incremento 4); investigar por qué un frame tan pequeño retiene ~42 MB de GPU queda como trabajo futuro.
- **Incremento 2 (H2.4)**: el estilo `expand` del cursor (animación de 150 ms en cada cambio de fase) no cambia la memoria: 75 MB con foco y parpadeando, igual que `blink`, porque los pasos de la animación son 320 bytes preconstruidos y un frame no escribe nada. La CPU sube de ≈ 0,3 % a ≈ 3,2 % de un núcleo (medido en 30 s, dos ejecuciones), por los ~17 frames por segundo durante las transiciones (~1,7 ms de CPU cada uno). El estilo por defecto sigue siendo `blink`.
- **Incremento 3 (H3.2)**: la pantalla alternativa es una rejilla de `filas × columnas × 8` bytes (15 KB con 24×80, 96 KB con 60×200) que se asigna al entrar y se libera al salir; el test de `dhat` lo comprueba (entrar suma una rejilla, salir devuelve la memoria, 1 000 ciclos no la hacen crecer). Medido por el usuario en su ventana real tras usar `less` y salir con `q`: 78 MB con foco y el cursor parpadeando y 36 MB sin foco, frente a 75 y 32–33 MB antes (la diferencia no es atribuible a la rejilla, que son 15 KB). Con esas lecturas el `phys_footprint_peak` fue de 126 MB frente a los 110 MB de las sesiones anteriores: no se ha investigado la causa (el arranque o el dibujado de `less` son candidatos).
- **Incremento 3 (H3.4)**: los modos de teclas, ratón y foco son un puñado de bytes en `Terminal` y el acumulador de la rueda es un número; no hay memoria que crezca con el uso. Medido por el usuario con `footprint` en su ventana real (la orden se ejecutaba desde otra terminal): **32 MB** antes de abrir nada, **109 MB** con `vim` abierto moviendo el cursor con la rueda (`phys_footprint_peak` 110 MB, igual que en las sesiones anteriores; 75 MB de ellos son memoria gráfica) y **75 MB** cinco segundos después de cerrarlo con `:q` (41 MB gráficos). La memoria **no vuelve a los 32 MB** de antes de `vim` en esa lectura: es la memoria de trabajo de la GPU retenida tras dibujar muchos frames seguidos, la misma que ya apareció en H2.2 (74–75 MB) y H3.2 (78 MB tras `less`). No se ha investigado por qué se retiene ni si baja con más tiempo (no se hizo una cuarta lectura). El pico de 110 MB es el mismo de H2.1 y H2.2, y menor que los 126 MB de H3.2.
- **Incremento 4 (H4.1)**: la configuración se lee una vez al arrancar y solo queda en memoria la tabla de la paleta (768 bytes en el renderer). Medido por el usuario con `footprint`, en `release` y en reposo: con un archivo que fija `cursor-blink = false`, **27 MB** en tres lecturas seguidas (`phys_footprint_peak` 106 MB); sin archivo, con el cursor parpadeando, **73 MB** y, en una segunda lectura, **31 MB** (pico 110 MB). Es lo mismo que en H2.2 (74–75 MB con foco y el cursor parpadeando, ≈ 30 MB sin parpadeo o sin foco): leer el archivo no cambia la memoria. No se comprobó que la lectura de 31 MB fuera sin foco; la orden se ejecutaba desde otra terminal.
- **Incremento 4 (H4.2)**: la recarga en caliente añade dos hilos bloqueados en reposo (el de FSEvents de `notify`, y el de `SIGUSR2`) y 100 KB de binario (4,26 → 4,36 MB). Medido en `release` con `footprint -f bytes`, ventana en reposo y `cursor-blink = false` en un archivo (con el cursor fijo para no tapar la diferencia con el ruido de la GPU), dos ejecuciones alternadas contra `main`: **32,29 y 32,24 MB** sin la vigilancia y **32,36 y 32,38 MB** con ella, es decir, unos **0,1 MB** más (por debajo del 1 MB que fijaba R14 para reconsiderarla). `phys_footprint_peak` 110 MB en todas, igual que antes. CPU en reposo: **0,00 s en 10 s** con y sin la vigilancia (tres ejecuciones cada una). Se usa `notify` 8.2.2.
- **Incremento 4 (H4.3)**: la lista de errores no se conserva: solo queda el título (una cadena de unas decenas de bytes) y `Gui` la sustituye al recargar. Medido en `release` con `footprint -f bytes`, ventana en reposo y `cursor-blink = false`: **32,2 y 32,9 MB** con un archivo válido, y **33,3 y 28,9 MB** con dos errores. Está dentro de la variación de siempre entre ejecuciones (27–33 MB sin parpadeo), así que no hay un cambio atribuible.
- **Incremento 4 (H4.4)**: los cuatro temas son 3 KB de texto en el binario y solo se leen cuando se pide uno; no se guarda ninguna copia de los archivos: tras construir `Config` solo queda la lista de rutas a vigilar. Medido en `release` con `footprint -f bytes`, ventana en reposo y `cursor-blink = false`, con `theme = dracula` y tres `include`: **32,47, 32,39 y 32,52 MB** (antes 32,2–32,9 MB), sin cambio atribuible. El binario pasa de 4,36 a 4,39 MB (+33 KB). Un directorio más vigilado cuesta unos pocos KB en FSEvents.
- **Incremento 4 (H4.5)**: la opacidad va en el byte de alfa de cada instancia de celda (ya existía, con `0xff`), así que no hay buffers ni uniforms nuevos; el desenfoque lo dibuja el sistema. Medido en `release` con `footprint -f bytes`, ventana en reposo y `cursor-blink = false`, tres rondas: opaco **32,42, 32,59 y 32,47 MB**; con `background-opacity = 0.8` y `background-blur = 30` **31,88, 32,08 y 32,13 MB**. La transparencia no sube el `footprint` (R13: como mucho +1 MB). El binario no cambia de tamaño (4,39 MB): la llamada al sistema para el desenfoque son unas decenas de líneas.
- **Incremento 4 (H4.6)**: elegir el estilo del parpadeo en el `.conf` no añade datos ni hilos. Medido en `release` con `footprint -f bytes`, ventana con foco y el cursor parpadeando, tres rondas: `blink` **78,40, 78,41 y 78,28 MB**; `expand` **78,41, 78,35 y 78,43 MB**, sin diferencia (los ≈ 78 MB son los de tener un frame presentándose cada intervalo, como en H2.2). La CPU de `expand` sigue siendo la de H2.4 (≈ 3 % de un núcleo frente a ≈ 0,3 %).
- **Incremento 5 (H5.1)**: shapear cada fila con daño no añade estructuras que crezcan con el uso: el `Buffer` de `harfrust` se reutiliza, y la caché del atlas pasa de la clave por carácter a la clave por lo que muestra la celda (hasta 4 glifos de 4 bytes). La fuente se abre con `mmap`, como antes, y `harfrust` lee las mismas páginas. Medido por el usuario con `footprint` en `release` y con FantasqueSansM Nerd Font (una fuente de ligaduras) en su ventana real: **73 MB** en la primera lectura y **30 MB** cinco segundos después (`phys_footprint_peak` 115 MB), el mismo patrón que H4.1 (73 y 31 MB, pico 110 MB) y H2.2: la memoria de trabajo de la GPU retenida mientras el cursor parpadea con foco, que luego baja. No se midió Menlo con este cambio. El pico es 5 MB mayor que el de 110 MB de H2.1 a H4.1; no se ha investigado (el shaping y el atlas por glifo son candidatos, pero hay una sola medición). El binario no se ha medido.
- **Incremento 5 (H5.3)**: los emoji en color añaden un atlas RGBA que solo se crea con el primer emoji (1 MiB con celdas de 17×33), las fuentes de respaldo de `font-family` se abren al hacer falta y el respaldo del sistema son objetos de CoreText (`CTFont`) por fuente usada. Medido por el usuario con `footprint` en su ventana real, con el cursor parpadeando y con foco (una sola ronda, sin comparar contra `main`; no se anotó si era `release`): con la terminal recién abierta **34 MB** (lectura baja) y **76 MB** (alta); con `scripts/wide.sh` esperando, **37 y 80 MB**; con el script terminado y los emoji en la ventana, **38 y 80 MB** (`phys_footprint_peak` 121 MB). La alternancia entre la lectura baja y la alta es la de siempre (H2.2, H4.1, H4.6, H5.1): memoria de trabajo de la GPU mientras el cursor presenta frames, que además no cambia con `blink` o `expand`. Lo que añade usar emoji y CJK es de unos **3 a 4 MB** (de 34 a 37–38 MB y de 76 a 80 MB), sin crecer entre el script en marcha y el terminado, y la lectura baja queda dentro del objetivo de 40 MB. Está dentro de la variación entre ejecuciones (27–33 MB sin parpadeo en H4.x), así que no se atribuye con certeza a CoreText ni al atlas; no se hizo la comparación alternada contra `main`. El pico sube de 115 MB (H5.1) a 121 MB.
- **Incremento 5 (H5.5)**: `line-height`, `letter-spacing` y los pesos no añaden estructuras que crezcan con el uso: la celda ajustada son tres enteros y un desplazamiento, la fuente guarda las caras de la familia como referencias al mismo `mmap` (sin copias) y los pesos de una variable son un valor por estilo. Medido por el usuario con `footprint` en su ventana real con `line-height = 1.5`, el cursor parpadeando y con foco (una sola ronda; no se midió con los valores por defecto ni se comparó contra `main`, ni se anotó si era `release`): **33 MB** en la lectura baja y **77 MB** cinco segundos después (41 MB de memoria gráfica en propiedad), con `phys_footprint_peak` de 124 MB. Es la alternancia de siempre (H2.2, H4.1, H5.1, H5.3): memoria de trabajo de la GPU mientras el cursor presenta frames. La lectura baja queda dentro del objetivo de 40 MB y la alta en el mismo rango que H5.3 (76–80 MB). El pico sube de 121 MB (H5.3) a 124 MB, dentro de la variación entre ejecuciones (110–126 MB desde H2.1).
