# Diseño H3.5

Enlaces: [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md), [spec](spec.md).

## Reparto
Es el mismo que en [H3.4](../H3.4-app-keys-mouse/diseno.md):
```
winit ──► bamboo-app ──► bamboo-input ──► bytes ──► PTY
              ▲              ▲
              └── InputModes ┴── Terminal (bamboo-term)
```
- `bamboo-term` guarda las pilas y responde a la consulta. Expone en `InputModes` solo las banderas de la pantalla activa (`keyboard_flags: u8`), así que la aplicación no necesita saber en qué pantalla está para codificar.
- `bamboo-input` recibe en `KeyModes` un `disambiguate: bool` y decide los bytes. Sigue sin depender de `bamboo-term`.
- `bamboo-app` convierte `InputModes` en `KeyModes` en `pointer::key_modes` y, con el modo activo, pasa a `bamboo-input` la tecla sin modificadores cuando hace falta (R10).

## `bamboo-term`
- Un tipo nuevo, `KeyboardStack`, en su propio módulo (`keyboard.rs`), con tests propios:
  ```rust
  struct KeyboardStack {
      flags: u8,                 // las banderas en vigor
      saved: [u8; STACK_LIMIT],  // anillo de entradas apiladas
      start: u8,                 // índice de la más antigua
      len: u8,
  }
  ```
  - `push(flags)`: guarda `self.flags` en el anillo y pone `flags & SUPPORTED`. Con el anillo lleno avanza `start` (desaloja la más antigua, R5).
  - `pop(n)`: quita `n` entradas desde la más reciente. La última que quita pasa a ser `flags`. Si se pide más de lo que hay, vacía el anillo y pone `flags = 0` (R2).
  - `set(flags, mode)`: modo 1 sustituye, 2 hace `|=` y 3 hace `&= !`. Siempre se filtra con `SUPPORTED`. Un modo desconocido se ignora.
  - `STACK_LIMIT = 16` y `SUPPORTED = 0b1`. Ampliar el soporte a otros niveles es cambiar `SUPPORTED` y la codificación.
  - Es `Copy`, de 19 bytes, sin memoria dinámica (R11).
- `Terminal` tiene un campo `keyboard: KeyboardStack` con el estado de la pantalla activa. La pantalla inactiva guarda el suyo en `Inactive`, junto a su rejilla y su cursor guardado, como ya se hace con el resto de su estado.
  - Al entrar en la pantalla alternativa, el de la principal pasa a `Inactive` y la alternativa empieza con `KeyboardStack::default()`, porque cada entrada es una pantalla nueva. Al salir, vuelve el de la principal tal como estaba (R4).
  - `reset()` (`ESC c`) descarta la alternativa y reinicia el de la principal.
- `csi_dispatch` (R2, R3, R6):
  - Con `action == 'u'`, antes de los bloques por intermediario, `keyboard_protocol` atiende `>` (`push`, con el parámetro sin valor por defecto), `<` (`pop`, por defecto 1), `=` (`set`, modo por defecto 1) y `?` (responde `CSI ? flags u`). Devuelve si la secuencia era suya.
  - `CSI u` sin intermediarios no cambia: sigue en `restore_cursor`.
  - `vte` entrega `<` y `=` como intermediarios, igual que `>` y `?` (comprobado por los tests de R2).
- `InputModes` gana `keyboard_flags: u8` (por defecto 0), que `input_modes()` rellena con el de la pantalla activa.

## `bamboo-input`
- `KeyModes` gana `disambiguate: bool`.
- `encode` gana al principio una rama: si `modes.disambiguate`, llama a `encode_disambiguated(key, mods, modes)`. Si no, sigue exactamente el camino actual (R9). El código existente no se toca, así que los tests de hoy siguen siendo la prueba de R9.
- `encode_disambiguated`:
  - `Escape` → `CSI 27 [; m] u`.
  - `Enter`, `Tab` y `Backspace`: sin `shift`, `alt` ni `ctrl`, delega en el camino clásico (incluido LNM). Con modificadores, `CSI 13/9/127 ; m u`.
  - `Text(t)`:
    - sin `ctrl` ni `meta` → el texto tal cual (incluye `shift` y `option` componiendo).
    - con `ctrl` o `meta`, si `t` es un solo carácter → `CSI código ; m u`, con `código` el carácter en minúscula (`char::to_lowercase`, si da uno solo).
    - si `t` tiene más de un carácter, se envía el texto (no hay código único).
  - `Keypad(k)`: si tiene texto, se trata como `Text` de ese texto; `KeypadKey::Enter` → `CSI 57414 [; m] u`.
  - Flechas, `Home`, `End`, `Insert`, `Delete`, `PageUp`, `PageDown` y `Function` → el camino clásico. DECCKM sigue valiendo.
  - `m` es `1 + shift + 2·alt + 4·ctrl`, los mismos pesos que `Modifiers::xterm_param`. Para las teclas de texto, `alt` cuenta solo si `option` actúa como Meta (`mods.meta`), porque si compone el resultado ya es texto. Para `Escape`, `Enter`, `Tab` y `Backspace` se usa `xterm_param` tal cual, igual que las flechas de hoy.
- La salida usa `Cow::Owned` con un `Vec` pequeño, como las teclas modificadas de hoy.

## `bamboo-app`
- `pointer::key_modes` copia `disambiguate: modes.keyboard_flags & 1 != 0`.
- `handle_key` copia los modos del terminal antes de traducir la tecla (antes lo hacía después), porque la traducción depende de ellos.
- `translate_key` recibe también la tecla sin modificadores (`base_key`, de `event.key_without_modifiers()`, la misma fuente que ya usa `trigger_of`) y los `KeyModes`. Con el modo activo y `ctrl` o Meta pulsados, una tecla de carácter se traduce a `Key::Text` con esa tecla. Así `ctrl+shift+a` da `a` y `ctrl+shift+2` da `2` aunque el teclado produzca `A` o `@` (R7, R10).
  - Esta regla se aísla en una función pura, `pointer::key_text(text, base, mods, modes) -> &str`, para probarla sin winit.
  - `trigger_of` llama a `translate_key` solo para teclas que no son caracteres, con los modos clásicos: el protocolo no cambia los atajos.
- Los atajos (`Keybinds`, `Sequencer`) no cambian: se resuelven antes de codificar (R8). El `bytes_of` que usa el `Sequencer` para repetir teclas ya llama a `encode` con los mismos `modes`, así que una secuencia cancelada se repite con la codificación correcta.
- La selección con `shift+flecha` (`extend_key`) va antes de la codificación y no cambia.

## Alternativas descartadas
- **Un `Key::Text { text, base }` con la tecla sin modificadores siempre presente.** Cambiaría todas las llamadas y los tests de `bamboo-input` para algo que solo hace falta con el modo activo. La aplicación ya tiene la información y puede elegir qué texto pasar.
- **Guardar la pila como `Vec<u8>`.** Reserva memoria que una aplicación descuidada puede hacer crecer; con el límite de 16, un arreglo fijo es más simple y no reserva nada.
- **Dos campos fijos, `keyboard_main` y `keyboard_alt`.** Funciona, pero el resto del estado de la pantalla inactiva ya vive en `Inactive`; guardar ahí la pila sigue el mismo patrón y no deja estado de la alternativa cuando no existe.
- **Una sola pila compartida por las dos pantallas.** El protocolo pide pilas separadas, y una aplicación a pantalla completa que termina mal dejaría la shell con el modo activo.
- **Guardar todas las banderas que pide la aplicación y filtrar al codificar.** La consulta respondería bits que no se implementan, y la aplicación creería que el terminal hace cosas que no hace.
