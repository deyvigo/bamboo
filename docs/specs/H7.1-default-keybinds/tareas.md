# Tareas H7.1

- [x] Aprobar las decisiones de la spec

**A. La tabla (`utrr-input`)**
- [x] `Action`, `BindKey`, `BindMods`, `Trigger` y `Platform`, con tests (R1, R2)
- [x] `Keybinds::defaults` para macOS y Linux, `get` y `with_user`, con tests (R3, R5, R6)
- [x] `main_screen_only` y la regla de la pantalla alternativa, con tests (R8)
- [x] Quitar las convenciones de macOS de `encode` y migrar sus tests a la tabla (R15, R16)
- [x] Quitar `clipboard_key`, `scroll_key` y sus tipos, migrando sus tests (R1, R9)
- [x] Test de tamaño de la tabla (`heap_bytes`) (R17)

**B. Aplicación (`utrr-app`)**
- [x] `trigger_of` y la consulta en `handle_key` (R4, R14)
- [x] `apply_action`: `copy`, `paste`, `scroll_*` y `send_text`, con tests (R9)
- [x] Tamaño de fuente en sesión y su relación con la recarga, con tests (R10)
- [x] `clear_screen` y `Terminal::clear_history` público, con tests (R11)
- [x] `reload_config`, `search` y `open_config` (R12, R13)

**Cierre**
- [x] Documentación (`atajos.md`, `arquitectura.md`, `memoria.md`) (R18)
- [x] `footprint`: no hace falta, H7.1 no añade nada que crezca con el uso (R17)
- [ ] Comprobación manual en la ventana real
- [ ] Marcar H7.1 como verificada en la historia, la spec y `specs/README.md`
- [x] fmt, clippy y test en local; falta la CI
