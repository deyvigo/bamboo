# Spec H7.4 — Enviar texto

Historia: [incremento-07-atajos.md](../../historias/incremento-07-atajos.md#h74-enviar-texto)

**Estado: Verificada**

## Alcance
Un atajo puede escribir texto en el shell: `keybind = cmd+g=send_text:git status\n`. La acción `SendText` ya existe desde [H7.1](../H7.1-default-keybinds/spec.md) (los atajos de edición de macOS la usan) y la aplicación ya sabe ejecutarla; lo que falta es **leerla del `.conf`**. Hoy [H7.2](../H7.2-keybind-config/spec.md) avisa «`send_text` is not available yet». Esta historia lee el texto con sus escapes (`\x1b`, `\n`, `\t`…), lo escribe de vuelta en forma canónica y lo documenta.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| `bamboo +list-actions` y `+list-keybinds` (que mostrarán el texto en forma canónica) | H7.5 |
| Escapes con nombre aparte de `\n`, `\r`, `\t` y `\\` (`\e`, `\a`, `\0`…) y `\u{…}` | No se hace (decisión 2) |
| Enviar el texto como pegado entre corchetes o con el protocolo de teclado extendido | No se hace: el texto va al shell tal cual, como si se tecleara (decisión 4) |
| Variables o expansión dentro del texto (`$HOME`, la selección, el portapapeles) | No se hace |

## Requisitos
**Sintaxis (`bamboo-input`)**
- **R1** La acción `send_text:<texto>` pone en el atajo `Action::SendText` con los bytes del texto. El texto es **todo lo que sigue al primer `:`** hasta el final de la línea, tal cual: puede contener `=`, `:`, `>`, `+` y espacios (también al principio). El nombre `send_text` no distingue mayúsculas; el texto sí.
- **R2** **Escapes**: `\xNN` (exactamente dos dígitos hexadecimales, en mayúsculas o minúsculas) da ese byte; `\n` (LF, `0x0a`), `\r` (CR, `0x0d`), `\t` (TAB, `0x09`) y `\\` (una barra). Cualquier otro carácter se toma con sus bytes UTF-8 (`ñ`, `→`).
- **R3** Errores, con el formato de H7.2 («`keybind`: … in `<valor>`»):
  - `send_text` sin `:` o con el texto vacío: «`send_text` needs some text».
  - Un escape desconocido (`\q`): «unknown escape `\q` in the text; use `\xNN`, `\n`, `\r`, `\t` or `\\`».
  - `\x` sin dos dígitos hexadecimales (`\x1`, `\xg0`, `\x` al final): «`\x` needs two hex digits».
  - Una `\` al final del texto: «the text ends in a lone `\`».
- **R4** **Forma canónica** (`Display` de `Action`, la que usan `+show-config` y los avisos): los caracteres imprimibles se escriben tal cual (también los no ASCII, si son UTF-8 válido); `\n`, `\r` y `\t` con su nombre; `\` como `\\`; los demás bytes de control, `DEL` y los bytes que no son UTF-8 válido como `\xNN` en minúsculas. Además, para que la línea se lea igual al volver a cargarla:
  - un espacio **al final** del texto se escribe `\x20` (la línea se recorta al leerla), y cualquier otro blanco final con los `\xNN` de sus bytes;
  - un `#` precedido de un blanco se escribe `\x23` (sería un comentario, [configuracion.md](../../configuracion.md#sintaxis)).
  Leer la forma canónica da los mismos bytes (ida y vuelta).
- **R5** `KeybindError::NotAvailableYet` desaparece: ya no hay acciones que lo usen.

**Configuración (`bamboo-config`)**
- **R6** Una línea con `send_text:` se aplica como cualquier otro atajo: de uno o de varios pasos (`ctrl+a>g=send_text:git status\n`), sobre un atajo de por defecto (sin aviso) y con los conflictos de H7.2 y H7.3: dos líneas para el mismo atajo con textos distintos avisan; con el mismo texto (aunque esté escrito distinto, `\x0a` y `\n`) no.
- **R7** `+show-config` escribe cada `send_text` en forma canónica (R4) y la plantilla trae un ejemplo comentado.

**Aplicación (`bamboo-app`)**
- **R8** El atajo escribe los bytes en el PTY de una vez, como lo que se teclea: la vista vuelve al final y la selección se borra (ya lo hace `SendText` desde H7.1). Vale en la pantalla principal y en la alternativa. No se envuelve en pegado entre corchetes ni se codifica.

**Memoria y documentación**
- **R9** El texto se guarda como `Box<[u8]>` (sin capacidad sobrante) dentro del trie y `heap_bytes` lo cuenta, como ya hace. Ejecutar el atajo no asigna memoria.
- **R10** Se actualizan `atajos.md` (la sección de `send_text` con los escapes, la forma canónica y ejemplos; quitar «avisa not available yet»), `configuracion.md`, `docs/ejemplos/bamboo.conf` y `memoria.md`.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `send_text:<texto>` admite escapes (`\x1b`, `\n`, `\t`) | R1, R2, R3 | Tests de `bamboo-input`: cada escape de R2, mayúsculas en `\xNN`, texto con `=`, `:`, `>`, `+`, espacios y UTF-8; el nombre sin distinguir mayúsculas; cada error de R3 | Cumplido |
| Forma canónica | R4, R7 | Tests de `bamboo-input`: ida y vuelta de textos con bytes de control, `\`, UTF-8, bytes no UTF-8, espacio final y ` #`; los atajos por defecto se escriben como en `atajos.md`. Test de `bamboo-config`: `+show-config` y `strip_comment` sobre la forma canónica dan el mismo texto | Cumplido |
| Se aplica como cualquier atajo | R5, R6 | Tests de `bamboo-config`: la línea ya no avisa y entra en `config.keybinds`; en una secuencia; conflicto con textos distintos y no con el mismo escrito distinto; los errores de R3 avisan en su línea | Cumplido |
| Se ve en la ventana real | R8 | Manual: `keybind = cmd+g=send_text:echo hola\n` (se ejecuta), `keybind = ctrl+a>l=send_text:ls -la\n`, `send_text:\x1b[A` (la flecha arriba del historial del shell), con la vista desplazada (vuelve al final) y dentro de `vim` | Cumplido |
| Memoria | R9 | Test de `heap_bytes` con un `send_text` largo del usuario | Cumplido |
| Documentación | R10 | `atajos.md`, `configuracion.md`, `bamboo.conf`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

El test de H7.2 que fijaba el aviso «`send_text` is not available yet» se actualiza: `cmd+j=send_text:a` se aplica.

## Decisiones (aprobadas)
1. **El texto es literal hasta el final de la línea** (R1), sin comillas: `send_text:git commit -m "x"\n` envía las comillas. Se conservan los espacios del principio (`send_text: ls`), porque el texto es lo que el usuario quiere teclear. Los del final los recorta el lector de la configuración, así que se escriben `\x20`. La alternativa (texto entre comillas) obliga a escapar las comillas y no es lo que hacen Ghostty ni Kitty.
2. **Solo `\xNN`, `\n`, `\r`, `\t` y `\\`** (R2). Cubren el CA y todo lo que se manda a un shell (`\x1b` para `ESC`, `\x03` para `^C`). Un escape desconocido es un **error**, no se toma literal: `\e` o `\033` escritos por costumbre fallarían en silencio. Para un carácter no ASCII basta con escribirlo.
3. **La forma canónica escapa solo lo necesario** (R4): `\n`, `\r`, `\t` por su nombre (se leen mejor que `\x0a`) y `\xNN` para el resto de controles. Los atajos por defecto siguen escribiéndose `send_text:\x15`, `send_text:\x1bb`, como en `atajos.md`.
4. **Los bytes van al PTY tal cual**, como al teclear (R8): ni pegado entre corchetes ni aviso de varias líneas. `send_text:ls\n` debe ejecutar `ls`, que es para lo que sirve; con el pegado entre corchetes `zsh` no lo ejecutaría.
5. **La rama sale de `main`** (`feat/send-text`): H7.3 ya está fusionada.
