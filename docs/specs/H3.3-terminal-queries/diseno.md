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
| Colores por defecto de texto y fondo | `set_default_colors([u8; 3], [u8; 3])` | `OSC 10` y `OSC 11`. Los colores viven en la configuración de la aplicación y `bamboo-term` no depende de `bamboo-render`. |
| Tamaño de la celda en píxeles | `set_cell_pixels(ancho, alto)` | `CSI 14 t` y `CSI 16 t`. El tamaño del área de texto es `columnas × ancho` por `filas × alto`. |

Ambos son `Option` hasta que la aplicación los fija; sin ellos no se responde (R6, R7). La aplicación los fija al crear el `Terminal` y repite `set_cell_pixels` cuando cambia la escala de la pantalla.

## Dónde se despacha cada consulta
| Secuencia | Dónde | Respuesta |
|---|---|---|
| `CSI c`, `CSI 0 c` | `csi_dispatch`, sin intermedios | `ESC [ ? 62 ; 22 c` |
| `CSI > c`, `CSI > 0 c` | `csi_dispatch`, intermedio `>` | `ESC [ > 1 ; 10 ; 0 c` |
| `CSI > q`, `CSI > 0 q` | ídem | `ESC P > \| Bamboo <versión> ESC \` |
| `CSI 5 n`, `CSI 6 n` | `csi_dispatch`, sin intermedios | `ESC [ 0 n` y `ESC [ f ; c R` |
| `CSI 14/16/18/19 t` | ídem | `ESC [ 4/6/8/9 ; … t` |
| `OSC 10 ; ?`, `OSC 11 ; ?` | `osc_dispatch` (nuevo) | `OSC 10/11 ; rgb:… ` con el mismo terminador |

`vte` entrega el terminador del `OSC` en `bell_terminated`. La versión viene de `env!("CARGO_PKG_VERSION")` del paquete `bamboo-term`, que comparte la del espacio de trabajo.

## Formato del color
Cada canal de 8 bits `v` se escribe como `vv` en hexadecimal minúscula: `0x1a` es `1a1a`. Es lo que contesta xterm y lo que esperan `vim` y `bat` para decidir si el fondo es claro u oscuro.

## Alternativas descartadas
- **Escribir desde el hilo lector**: riesgo de bloqueo mutuo con una aplicación que no lea (decisión 1).
- **Un canal (`mpsc`) entre `Terminal` y la aplicación**: otro hilo y otra estructura para un `Vec<u8>` que se vacía bajo el mismo cerrojo que ya se toma.
- **Pasar un cierre `FnMut(&[u8])` a `Terminal` que escribe directamente**: acopla `bamboo-term` al PTY y obliga a escribir con el cerrojo del terminal tomado.
- **No acotar la cola**: ver la decisión 4.

## `vttest`
Con el tamaño de fuente configurable (H4.1) `vttest` cabe en la ventana. El menú 1 pasa tras R13 y R14; el menú 2 encontró tres desviaciones y el menú 6, una; todas están corregidas o aplazadas con su motivo, y los menús 1, 2 y 6 se repitieron en Bamboo con el mismo resultado que en Ghostty.

Las desviaciones que aparezcan se anotarán aquí, cada una con su decisión.

| Menú | Desviación | Decisión |
|---|---|---|
| 1, primera pantalla | Faltaba el marco de `E`: `ESC # 8` (DECALN) se ignoraba | Corregido (R13) |
| 1, primera pantalla | `vttest` activa `CSI ? 3 h` y `CSI ? 3 l` (DECCOLM, 132 y 80 columnas). Bamboo los ignora, así que la parte de 132 columnas se dibuja en el ancho real de la ventana y queda una fila de `+` de más | Corregido (R14): se cambian las columnas lógicas a 132 u 80 sin tocar la ventana, y solo tras `?40`, como Ghostty. `vttest` hace `CSI 42 C` esperando que el cursor pare en la columna 80, y en una ventana de 97 paraba en la 97. El cambio ocurre dentro de `Terminal`, no en la aplicación, porque `vttest` sigue escribiendo en el mismo bloque de bytes; la aplicación lo detecta en `redraw`, bajo el mismo cerrojo que `update` |
| 2, "Test of TAB setting/resetting" | Las dos líneas de asteriscos no coinciden: Bamboo solo tiene paradas fijas cada 8 columnas y no implementa `ESC H`, `CSI g`, `CSI I` ni `CSI Z` | Corregido (R15); repetido en Bamboo: igual que en Ghostty |
| 2, "Graphic rendition test pattern", "Light background" | Con `CSI ? 5 h` Ghostty invierte la pantalla; Bamboo no cambia, porque `?5` se ignoraba | Corregido (R16); repetido en Bamboo: igual que en Ghostty |
| 2, "Test of the SAVE/RESTORE CURSOR feature" | En `line:` salen `q` y en `diamonds:`, el carácter `` ` ``: se ignora `ESC ( 0`, los gráficos de DEC. No es un problema de la fuente: es el carácter ASCII sin traducir | Corregido (R17); repetido en Bamboo: igual que en Ghostty, con las líneas y los rombos a la vista (no hizo falta fuente de reserva) |
| 6, "Set/Reset Mode - LineFeed / Newline" | Con `CSI 20 h` Intro enviaba solo `<13>` en lugar de `<13><10>`: LNM no estaba implementado | Corregido (R18); repetido en Bamboo: `<13> <10> -- OK` |
| 6, "Device Status Report", "Primary Device Attributes" | Pasan. En DA1 Bamboo responde `CSI ? 62 ; 22 c`; Ghostty añade `52` y `vttest` lo marca como valor erróneo | Sin cambios |
| 6, "Tertiary Device Attributes" | Bamboo contesta "not supported", igual que Ghostty | Aplazado: DA3 está fuera de alcance de H3.3 y es una consulta de VT420 que casi nada usa |
| 6, "Request Terminal Parameters" (DECREQTPARM) | Bamboo no contesta (`Bad format`), igual que Ghostty | Aplazado: es una consulta de VT100 que no usa ningún programa actual; no está en la spec |

