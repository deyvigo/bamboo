# Diseño H7.4

Enlaces: [spec](spec.md), [H7.1](../H7.1-default-keybinds/diseno.md), [H7.2](../H7.2-keybind-config/diseno.md), [H7.3](../H7.3-key-sequences/diseno.md), [atajos.md](../../atajos.md), [configuracion.md](../../configuracion.md).

## Dónde se engancha
```
bamboo-input  parse_keybind: `send_text` → parse_text(argument) → Action::SendText   R1 a R3
            KeybindError: MissingText, UnknownEscape, BadHexEscape, TrailingBackslash (sin NotAvailableYet)  R3, R5
            Display de Action::SendText: utf8_chunks + escapes de R4               R4
bamboo-config Loader::check_keybind: sin cambios (los conflictos comparan bytes)      R6
            load.rs: tests (aviso quitado, conflictos, ida y vuelta con strip_comment)  R6, R7
bamboo-app    sin cambios: apply_action ya hace show_what_is_typed + write_to_shell  R8
```

## `bamboo-input`
- **Leer.** En `parse_keybind`, `send_text` deja de devolver `NotAvailableYet` y llama a `parse_text(argument)`, que recorre los caracteres del argumento: `\` mira el siguiente (`n`, `r`, `t`, `\`, `x` + dos dígitos hexadecimales) y cualquier otro carácter se añade con `encode_utf8`. El resultado es un `Vec<u8>` que se convierte en `Box<[u8]>`. Sin argumento o con argumento vacío, `MissingText`. El argumento **no** se recorta (R1): `split_once(':')` deja el texto intacto y `action` ya llega recortada por el final.
- **Escribir.** `Display` recorre `bytes.utf8_chunks()`: de cada trozo válido escribe los caracteres (con `\n`, `\r`, `\t`, `\\`, y `\xNN` para los de control y `DEL`), y los bytes inválidos como `\xNN`. Los dos casos de R4 que dependen de la posición:
  - un espacio que es el último byte → `\x20`;
  - un `#` cuyo carácter anterior escrito es un espacio (o un tabulador, que se escribe `\t` y no cuenta) → `\x23`. Basta con mirar el espacio anterior: `strip_comment` exige espacio antes **y** después, pero escapar más es inofensivo y más simple.
- **Errores.** Mensajes de R3. `UnknownEscape(char)` lleva el carácter para el mensaje.

## `bamboo-config`
- No cambia el código: `check_keybind` compara `Action` con `==`, y dos textos con los mismos bytes son iguales aunque se escribieran distinto (R6). `effective` ya escribe cada directiva con `Display`.
- La plantilla añade una línea comentada: `# keybind = cmd+g=send_text:git status\n`.

## `bamboo-app`
- Nada nuevo: `Action::SendText` ya hace `show_what_is_typed` y `write_to_shell`. La verificación es manual (R8).

## Alternativas descartadas
- **Texto entre comillas** (`send_text:"ls\n"`): ver la decisión 1 de la spec.
- **Escapes desconocidos literales** (`\q` → `\q`): más permisivo, pero esconde errores como `\e` (decisión 2).
- **Forma canónica solo con `\xNN`**: más simple, pero `send_text:git status\x0a` se lee peor que `\n` y `ñ` saldría como `\xc3\xb1`.
- **Escapar todos los `#` y espacios**: más simple, pero `send_text:echo\x20hola` es ilegible. Solo se escapa lo que el lector de la configuración rompería.
