# Diseño H3.3

## El canal de respuestas
`Terminal` gana una cola de bytes, `replies: Vec<u8>`, y no sabe nada del PTY:

```
Terminal::take_replies(&mut self) -> Vec<u8>     // devuelve y vacía la cola
```

La cola se llena desde `csi_dispatch` y `osc_dispatch` con un único ayudante, `reply(&mut self, bytes)`, que respeta el límite de 1 024 bytes (R9): si la respuesta entera no cabe, se descarta entera, para no dejar una secuencia partida en la cola.

## Quién escribe al PTY
```
hilo lector:   Processor::advance(&mut terminal, bytes)   -> deja respuestas en la cola
               si no hay un evento Output pendiente: envía UserEvent::Output
hilo interfaz: al recibir Output: output_pending = false, take_replies(), pty.write_all(replies)
```
El orden importa: la interfaz pone `output_pending` a `false` **antes** de vaciar la cola. Si el lector deja una respuesta justo después de vaciarla, ve la marca a `false` y envía otro evento, así que no se pierde ninguna. Lo contrario, vaciar y luego borrar la marca, podría perder una.

El hilo lector no escribe nunca (ver la decisión 1 de la spec).

## Qué sabe `Terminal` de fuera
| Dato | Setter | Por qué |
|---|---|---|
| Colores por defecto de texto y fondo | `set_default_colors([u8; 3], [u8; 3])` | `OSC 10` y `OSC 11`. Los colores viven en la configuración de la aplicación y `utrr-term` no depende de `utrr-render`. |
| Tamaño de la celda en píxeles | `set_cell_pixels(ancho, alto)` | `CSI 14 t` y `CSI 16 t`. El tamaño del área de texto es `columnas × ancho` por `filas × alto`. |

Ambos son `Option` hasta que la aplicación los fija; sin ellos no se responde (R6, R7). La aplicación los fija al crear el `Terminal` y repite `set_cell_pixels` cuando cambia la escala de la pantalla.

## Dónde se despacha cada consulta
| Secuencia | Dónde | Respuesta |
|---|---|---|
| `CSI c`, `CSI 0 c` | `csi_dispatch`, sin intermedios | `ESC [ ? 62 ; 22 c` |
| `CSI > c`, `CSI > 0 c` | `csi_dispatch`, intermedio `>` | `ESC [ > 1 ; 10 ; 0 c` |
| `CSI > q`, `CSI > 0 q` | ídem | `ESC P > \| uTrr <versión> ESC \` |
| `CSI 5 n`, `CSI 6 n` | `csi_dispatch`, sin intermedios | `ESC [ 0 n` y `ESC [ f ; c R` |
| `CSI 14/16/18/19 t` | ídem | `ESC [ 4/6/8/9 ; … t` |
| `OSC 10 ; ?`, `OSC 11 ; ?` | `osc_dispatch` (nuevo) | `OSC 10/11 ; rgb:… ` con el mismo terminador |

`vte` entrega el terminador del `OSC` en `bell_terminated`. La versión viene de `env!("CARGO_PKG_VERSION")` del paquete `utrr-term`, que comparte la del espacio de trabajo.

## Formato del color
Cada canal de 8 bits `v` se escribe como `vv` en hexadecimal minúscula: `0x1a` es `1a1a`. Es lo que contesta xterm y lo que esperan `vim` y `bat` para decidir si el fondo es claro u oscuro.

## Alternativas descartadas
- **Escribir desde el hilo lector**: riesgo de bloqueo mutuo con una aplicación que no lea (decisión 1).
- **Un canal (`mpsc`) entre `Terminal` y la aplicación**: otro hilo y otra estructura para un `Vec<u8>` que se vacía bajo el mismo cerrojo que ya se toma.
- **Pasar un cierre `FnMut(&[u8])` a `Terminal` que escribe directamente**: acopla `utrr-term` al PTY y obliga a escribir con el cerrojo del terminal tomado.
- **No acotar la cola**: ver la decisión 4.

## `vttest`
La verificación completa queda aplazada hasta que exista el tamaño de fuente: con la fuente actual, demasiado grande, `vttest` necesita demasiado espacio. Lo siguiente es lo hallado hasta ahora en el menú 1.

Las desviaciones que aparezcan se anotarán aquí, cada una con su decisión.

| Menú | Desviación | Decisión |
|---|---|---|
| 1, primera pantalla | Faltaba el marco de `E`: `ESC # 8` (DECALN) se ignoraba | Corregido (R13) |
| 1, primera pantalla | `vttest` activa `CSI ? 3 h` y `CSI ? 3 l` (DECCOLM, 132 y 80 columnas). uTrr los ignora, así que la parte de 132 columnas se dibuja en el ancho real de la ventana y queda una fila de `+` de más | Corregido (R14): se cambian las columnas lógicas a 132 u 80 sin tocar la ventana, y solo tras `?40`, como Ghostty. `vttest` hace `CSI 42 C` esperando que el cursor pare en la columna 80, y en una ventana de 97 paraba en la 97. El cambio ocurre dentro de `Terminal`, no en la aplicación, porque `vttest` sigue escribiendo en el mismo bloque de bytes; la aplicación lo detecta en `redraw`, bajo el mismo cerrojo que `update` |
