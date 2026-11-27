# Diseño H7.3

Enlaces: [spec](spec.md), [H7.1](../H7.1-default-keybinds/diseno.md), [H7.2](../H7.2-keybind-config/diseno.md), [atajos.md](../../atajos.md), [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md).

## Dónde se engancha
```
bamboo-input  Directive::{Bind,Unbind}(Vec<Trigger>, …)        parse_keybind lee `a>b>c`           R1, R2
            Keybinds { root: HashMap<Trigger, Node> }         el trie                              R3, R4
              Node::{Action(Action), Prefix(HashMap<Trigger, Node>)}
              lookup(path, trigger, alternate) -> Lookup      R5
            Sequencer { pending, deadline }                   la máquina de estados                R7 a R12
bamboo-config keybind-sequence-timeout → Config.keybind_sequence_timeout: Duration   R13
            Loader: conflictos por prefijo                                                          R15
bamboo-app    Settings.sequence_timeout: Option<Duration>                                             R14
            Gui { sequencer }: handle_key → Sequencer::press → acción / encode / replay             R16
            about_to_wait: plazo del Sequencer                                                      R17
            título con el indicador; cancel() con el foco y la recarga                              R18, R19
```

## `bamboo-input`
- **El trie.** `Node` es un enum, así que «acción o prefijo» no se puede violar por construcción. `with_directives` camina el camino por pasos: para `Bind`, cada paso intermedio se convierte en `Prefix` (si era `Action`, se reemplaza) y el último en `Action`; para `Unbind`, se busca el nodo, se quita y se **poda** hacia arriba mientras el padre se quede sin hijos. Un atajo de un paso es la profundidad 1, así que todo lo de H7.1 y H7.2 sigue igual. `len()` y `heap_bytes()` recorren el trie.
- **`lookup`.** Camina `camino` y después `tecla`; si cae en `Action` aplica el filtro de la pantalla alternativa (el de `get` de H7.1) y si cae en `Prefix` devuelve `Prefix`. Como el camino se da como `&[Trigger]`, el `Sequencer` no guarda referencias al trie y la tabla puede cambiarse entre pulsaciones sin dejar un puntero colgado: solo se cancela (R19).
- **El `Sequencer`.** `pending: Vec<(Trigger, Option<Vec<u8>>)>` y `deadline: Option<Instant>`. `press` hace `lookup(pending triggers, trigger)`:
  - `Action` → vacía `pending`, devuelve `Action`.
  - `Prefix` → empuja `(trigger, bytes)`, `deadline = timeout.map(|t| now + t)` y devuelve `Pending`.
  - `None` con `pending` vacío → `Unbound`.
  - `None` con `pending` no vacío → vacía y devuelve `Cancelled { replay: bytes de lo pendiente, consumed }`, con `consumed = trigger == escape` y sin atajo, y entonces `replay` va vacío (R9).
  El plazo (`timeout`) lo recibe `press` como argumento (`Option<Duration>`), porque viene de `Settings` y puede cambiar con una recarga; el reloj también va como argumento, así que los tests no esperan de verdad.
- **Sintaxis.** `parse_keybind` parte el atajo en `>`, valida cada paso con `parse_trigger` y devuelve el `Vec<Trigger>`; la acción se lee como hasta ahora y las acciones de otros incrementos (`LATER_ACTIONS`) siguen devolviendo `Ok(None)` **después** de validar los pasos. `Display` de `KeybindEntry` une con `>`.
- **Escape en los tests de `parse`.** `escape` puede ser un paso (`ctrl+a>escape=copy`); el `Sequencer` solo lo trata especial cuando no continúa ningún atajo.

## `bamboo-config`
- **El plazo.** `Config.keybind_sequence_timeout: Duration` (defecto `1000ms`) y una función `duration(text, max)` junto a `size`, con su `duration_text` para `show`. Sirve también a `sidebar-animation` cuando llegue. `0` se guarda como `Duration::ZERO` y `Settings` lo convierte en `None`.
- **Conflictos.** El `Loader` guarda hoy un `HashMap<Trigger, …>`; pasa a un `Vec<(Vec<Trigger>, Option<PathBuf>, usize, Action)>` y compara por prefijo en los dos sentidos (el vector es el de las líneas `keybind` de una configuración: decenas, no miles). `Unbind` borra las entradas que empiezan por esa secuencia; `clear` y `keybind =` lo vacían.

## `bamboo-app`
- **`handle_key`.** Sustituye la consulta `self.settings.keybinds.get(...)` por `self.sequencer.press(...)`. Los bytes de la tecla se calculan antes con `encode` (con los modos del terminal en ese momento) y se pasan como `Option<Vec<u8>>`; solo se asignan cuando la tecla es un prefijo. Con `Cancelled`, `write_replay(bytes)` hace `show_what_is_typed` y escribe cada trozo, y si `consumed` es falso se repite `press` con la misma tecla.
- **Plazo.** `Gui::advance_sequence()` (como `advance_blink`) llama a `expire(now)`, escribe el `replay` y devuelve `sequencer.deadline()` para que `about_to_wait` lo sume al mínimo de los plazos.
- **Título.** `refresh_title` compone el título de siempre y, si hay secuencia pendiente, añade ` · ctrl+a …`. Se llama al empezar, avanzar y acabar la secuencia; ya solo toca la ventana si el texto cambia.
- **Foco y recarga.** `set_focused(false)` y `apply_settings` con `changes.keybinds` llaman a `sequencer.cancel()` y a `refresh_title`.

## Alternativas descartadas
- **Un indicador dentro de la rejilla (una «pastilla» abajo a la derecha):** hay que meterlo en el flujo de filas del renderer (formas, ligaduras, daño, selección). Es la historia H7.8 (aviso abajo a la derecha, con un buffer de instancias aparte como el del cursor); `refresh_title` se cambiará entonces por el aviso.
- **Un nodo que sea a la vez acción y prefijo con la acción diferida por el plazo:** cada pulsación de ese atajo esperaría el plazo entero.
- **Guardar en el `Sequencer` una referencia al nodo actual:** acopla su vida a la de la tabla y complica la recarga. Caminar el camino de nuevo en cada paso cuesta microsegundos con 1 o 2 pasos.
- **Guardar los `KeyEvent` de winit para repetirlos:** `bamboo-input` no conoce winit y los eventos llevan estado de la plataforma; los bytes ya codificados bastan para lo que es repetir una tecla en el shell.
