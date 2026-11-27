# Tareas H3.5

- [x] Aprobar las decisiones de la spec

**A. Estado (`bamboo-term`)**
- [x] `keyboard.rs` con `KeyboardStack` (`push`, `pop`, `set`, filtro de bits, anillo de 16), con tests (R1, R2, R5)
- [x] `CSI > u`, `CSI < u`, `CSI = u` y `CSI ? u` en `csi_dispatch`, comprobando que `<` y `=` llegan como intermediarios; `CSI u` sigue restaurando el cursor, con tests (R2, R3, R6)
- [x] Una pila por pantalla, reinicio de la alternativa al entrar y de las dos con `ESC c`, con tests (R4)
- [x] `InputModes::keyboard_flags` con las banderas de la pantalla activa, con test (R1, R4)

**B. Codificación (`bamboo-input`)**
- [x] `KeyModes::disambiguate` y la rama `encode_disambiguated`, con tests de cada caso de R7: `Escape`, `Enter`/`Tab`/`Backspace` con y sin modificadores y con LNM, texto con `shift`, con `ctrl`, con Meta y con `option` componiendo, teclado numérico, flechas y teclas de función con DECCKM (R7)
- [x] Tests: `cmd` sigue sin producir bytes con el modo activo; con `disambiguate = false` los tests anteriores pasan sin cambios (solo ganan el campo nuevo en sus constantes) y `shift+Enter` sigue siendo `\r` con cualquier modificador (R8, R9)

**C. Aplicación (`bamboo-app`)**
- [x] `pointer::key_modes` con `disambiguate` (R10)
- [x] `pointer::key_text` y su uso en `translate_key`, con tests sin winit (`ctrl+shift+a` → `a`) (R10)

**Cierre**
- [x] Comprobación manual en Bamboo: Claude Code (`shift+Enter` hace salto de línea, `Enter` envía; al salir, zsh recibe `\r` con `shift+Enter`), `vim` y `less` igual que antes, `nvim` si está instalado (todos)
- [x] Memoria: `footprint` en reposo y con Claude Code abierto, en `memoria.md` (R11)
- [x] Documentación: en `atajos.md`, precisar la línea de «Protocolo de teclado extendido» (hoy lo anuncia sin estar hecho): protocolo de kitty, nivel «desambiguar»; y una nota sobre `shift+enter=send_text:\x1b\r` para programas que no piden el protocolo
- [x] Marcar H3.5 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde de cada fase
