# Diseño H2.4

## Pasos preconstruidos
El buffer del cursor (H2.2) pasa de una instancia a `STEPS` (16) instancias de 20 bytes (320 bytes):

| Índice | Contenido |
|---|---|
| 0 | El cursor estático de H2.2, a tamaño completo (bloque con colores intercambiados en la CPU, o franja o contorno en el *shader*). |
| `k` en `1..STEPS` | La misma celda con colores normales, la forma del cursor y el bit de "animado". Fracción `k / STEPS`. |

En cada frame, con el nivel del parpadeo `level` en 0..1, `k = round(level · STEPS)`:
- `k = 0`: no se dibuja el cursor.
- `k = STEPS`: se dibuja la instancia 0 (idéntica a H2.2, R4).
- Otro `k`: se dibuja la instancia `k`, con `pass.draw(0..6, k..k+1)`.

Elegir `k` solo cambia el rango del `draw`: no se escribe nada (R6). El buffer se reescribe, 320 bytes, cuando cambia el cursor, como en H2.2. Con `blink`, o sin foco (contorno hueco), solo se escribe y se usa la instancia 0.

## *Shader*
- La instancia animada lleva en el bit 31 del byte de decoraciones la marca de "animado". El *shader* obtiene `k` de `@builtin(instance_index)` (con `first_instance`, el índice incluye el inicio del rango) y calcula `fraction = k / STEPS`. Solo las instancias marcadas lo usan: en la rejilla el índice es la posición de la celda y se ignora.
- Banda vertical centrada: `|y − alto/2| < fraction · alto/2`; banda horizontal para el subrayado, con el ancho.
- **Bloque** (código 1 con la marca): dentro de la banda, `mix(cursor_color, background, cobertura)`; fuera, los colores normales de la instancia.
- **Barra y subrayado**: la franja de H2.2 recortada a la banda.
- Hace falta el color de fondo del terminal en los uniformes: el campo `padding` de los uniformes (hoy relleno) pasa a `background`, así que el tamaño sigue siendo de 40 bytes.

## Reloj
`Blink` (puro) añade el instante del último cambio de fase y dos funciones, con la duración de la transición como argumento:
- `level(ahora, transición)`: 1 si está encendido y la transición terminó, 0 si está apagado y terminó, y entre medias la curva suave (`ease in-out`) creciente o decreciente. Con `transición` cero es el 0 o 1 de H2.2.
- `animating(ahora, transición)`: hay transición en marcha.
- `deadline` devuelve `ahora + frame` (~16 ms) durante una transición y el siguiente cambio de fase fuera de ella.

`reset` (actividad) deja la fase encendida con el último cambio en el pasado, es decir, al tamaño completo y sin transición (R7).

## Aplicación
`advance_blink` hace `tick`, calcula `level` y llama a `renderer.set_cursor_level(level)` (que sustituye a `set_blink_on`: `blink` pasa 0,0 o 1,0). El estilo es la constante `CURSOR_BLINK_STYLE`; con `blink` la transición es cero.

## Alternativas descartadas
- **Subir la fracción en un uniforme o una instancia en cada frame**: una `queue.write_buffer` por frame costó ~36 MB de `footprint` (ver H2.2).
- **Datos inmediatos (*push constants*) por frame**: podrían evitar el buffer, pero la API de `wgpu` 30 no se ha comprobado y los pasos preconstruidos ya cuestan 320 bytes.
- **Animar con el temporizador de 530 ms y un `Poll` continuo**: gastaría CPU en toda la fase; solo hay frames durante la transición (R5).

## Memoria y CPU
Medido en `release`, ventana enfocada y en reposo con el cursor parpadeando, sesión de 30 s tras 4 s de arranque:

| Estilo | `footprint` | CPU en 30 s |
|---|---|---|
| `blink` | 75 MB | +0,10 s (≈ 0,3 % de un núcleo) |
| `expand` | 75 MB | +0,95 s y +0,93 s en dos ejecuciones (≈ 3,2 %) |

La memoria no cambia: los pasos son 320 bytes y no se escribe nada por frame. La CPU sube porque hay más frames: con `expand` cada fase de 530 ms tiene 150 ms de transición a ~60 Hz, unos 17 frames por segundo frente a los ~2 de `blink`, y cada frame cuesta ~1,7 ms de CPU (preparar el pase, enviar y presentar), igual en los dos estilos. Reducirlo es posible con una transición más corta o menos frames por segundo, a costa de suavidad; se decide al ver el resultado.

