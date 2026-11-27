# Diseño H1.1

## Dependencias
| Crate | Dónde | Notas |
|---|---|---|
| `rustix` 1 | `bamboo-pty` | `default-features = false`, `features = ["std", "pty", "process", "termios", "stdio"]`. Ofrece `openpt`, `grantpt`, `unlockpt`, `ptsname`, `tcsetwinsize`, `setsid` e `ioctl_tiocsctty` en API segura, como indica [arquitectura.md](../../arquitectura.md#stack). |

No se añade `crossbeam-channel` todavía: los callbacks y el `EventLoopProxy` bastan; el canal llega cuando haga falta.

## `bamboo-pty`
```
SpawnOptions { program, args, env, size }
SpawnOptions::default_shell() -> SpawnOptions     // R2, R3
Pty::spawn(options, on_data, on_exit) -> io::Result<Pty>
Pty::write_all(&self, &[u8]) -> io::Result<()>
impl Drop for Pty                                  // R9
```
- **Apertura**: `openpt(RDWR | NOCTTY)` → `grantpt` → `unlockpt` → `ptsname` → abrir el esclavo. macOS no admite `CLOEXEC` en `openpt`, así que se activa con `fcntl_setfd` sobre el maestro.
- **Lanzamiento**: `std::process::Command` con el esclavo como `stdin`, `stdout` y `stderr`, y un `pre_exec` que llama a `setsid()` e `ioctl_tiocsctty(stdin)`. `std` ya restablece `SIGPIPE` en el hijo. El `pre_exec` es el único bloque `unsafe` y solo contiene llamadas seguras de `rustix`.
- **Tamaño inicial**: `tcsetwinsize` antes del `spawn`, de modo que la shell lo vea desde el primer momento (80×24). Se aplica **sobre el esclavo ya abierto**: macOS devuelve `ENOTTY` si se hace sobre el maestro mientras el esclavo sigue cerrado.
- **Hilo lector**: `thread::Builder::new().name("bamboo-pty-reader").stack_size(256 * 1024)`. El buffer de 64 KB vive en el heap, se crea una vez y se reutiliza, para dejar la pila libre para los analizadores de H1.2. Lee con un `File` construido desde un duplicado del maestro; reintenta `Interrupted` y trata `Ok(0)` y `EIO` como fin.
- **Escritura**: el hilo principal escribe con su propio descriptor del maestro. Escribe en bucle hasta enviar todo. Una escritura que bloquee (la shell no lee y el buffer del kernel está lleno) es un riesgo conocido; se revisará con el pegado de texto grande en el incremento 6.
- **Drop**: se llama a `Child::kill` (ignorando el error si ya terminó) y a `Child::wait`. El hilo lector **no** se espera con `join`: si un trabajo en segundo plano sobrevive a la shell y mantiene abierta la terminal, esperar bloquearía el cierre. El hilo termina solo cuando se cierra el último descriptor del esclavo. `Pty::pid` expone el pid para los tests y para H1.4.

## `bamboo-input`
- Tipos propios: `Key<'a>` (`Text(&str)`, `Enter`, `Backspace`, `Tab`, `Escape`, `ArrowUp`/`Down`/`Left`/`Right`) y `Modifiers { shift, alt, ctrl, logo }`.
- `encode(key, mods) -> Option<Cow<'a, [u8]>>`: las secuencias fijas son `Borrowed`; solo `Ctrl`+letra y las flechas con modificadores asignan.
- Sin dependencias de winit: se prueba con tests unitarios y el mismo tipo servirá a los atajos del incremento 7.

## `bamboo-app`
- El bucle pasa a `EventLoop::<UserEvent>::with_user_event()`. `UserEvent::ShellExited` lo envía el hilo lector mediante `EventLoopProxy` (R10).
- Conversión winit → `bamboo-input`: con `Ctrl` pulsado se usa la tecla lógica (`Key::Character`), porque en macOS `KeyEvent::text` puede venir ya como carácter de control; sin `Ctrl` se usa `KeyEvent::text`, que ya refleja la distribución, `Shift` y las teclas muertas. Se guardan los modificadores con `ModifiersChanged`.
- `window.set_ime_allowed(true)` y `Ime::Commit(text)` se escriben tal cual. Según el código de winit 0.30 en macOS (`view.rs`), cuando el IME consume una tecla emite solo `Ime::Commit` y no el `KeyboardInput` correspondiente, así que las dos vías no duplican caracteres. Las teclas sin texto asociado (por ejemplo Supr) se ignoran en lugar de enviar caracteres de uso privado.
- `BAMBOO_DUMP_PTY=1`: el callback de datos escribe en `stdout` con `write_all`. Sin la variable, descarta.

## Decisiones y riesgos
- **Flechas en modo normal**: sin parser de secuencias aún no se conoce DECCKM. zsh enlaza tanto `ESC [ A` como `ESC O A` en sus mapas por defecto, pero algunos temas y plugins enlazan solo `terminfo[kcuu1]` (`ESC O A`). Si en la prueba manual con tu configuración fallan las flechas, esto es la causa probable y se resolverá en el incremento 3 al soportar DECCKM.
- **Movimiento con modificadores**: `Cmd+←/→` → `Ctrl+A`/`Ctrl+E` y `Option+←/→` → `ESC b`/`ESC f`, por la misma razón que el borrado. `Ctrl+←/→` mantiene la secuencia xterm (`ESC [ 1 ; 5 D/C`), que zsh enlaza a `backward-word`/`forward-word` en muchas configuraciones; en macOS, el sistema suele capturar `Ctrl+←/→` para cambiar de escritorio antes de que lleguen a la aplicación.
- **Borrado con modificadores**: `Cmd+Backspace` → `Ctrl+U`, `Ctrl+Backspace` → `Ctrl+W` y `Option+Backspace` → `ESC DEL`, como hacen los emuladores habituales en macOS. Son valores fijos por ahora; en el incremento 7 pasarán a ser atajos por defecto (`send_text:`, [H7.4](../../historias/incremento-07-atajos.md#h74-enviar-texto)) que un atajo del usuario sobrescribe, según la prioridad de [atajos.md](../../atajos.md#prioridad).
- **Shell por defecto**: `$SHELL` aunque no sea zsh, según [configuracion.md](../../configuracion.md); el criterio de aceptación de zsh se verifica con zsh explícito.
- **Variables de entorno**: el hijo hereda el entorno del proceso; solo se añaden o sustituyen las de R3. El terminfo propio y `ZDOTDIR` llegan en los incrementos 10 y 12.

## Alternativas descartadas
- `forkpty` de `libc` o `portable-pty`: añaden dependencias y `unsafe` o una abstracción que no necesitamos; `rustix` ya está en el stack.
- Canal `crossbeam` desde el principio: sin consumidor aún, el callback es suficiente y más simple.
- Pasar el buffer del lector como `Vec<u8>` por evento: asigna en cada lectura, contrario a [memoria.md](../../memoria.md#técnicas-por-componente).
