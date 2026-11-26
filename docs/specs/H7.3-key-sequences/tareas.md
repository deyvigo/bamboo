# Tareas H7.3

- [x] Aprobar las decisiones de la spec

**A. Sintaxis y trie (`utrr-input`)**
- [x] `Directive` con secuencias, `parse_keybind` con pasos y la forma canónica, con tests (R1, R2)
- [x] `Keybinds` como trie: `Node`, `with_directives`, poda, `lookup`, `len` y `heap_bytes`, con tests (R3 a R6, R20)
- [x] `Sequencer`: `press`, `expire`, `deadline`, `cancel` y `pending_text`, con tests (R7 a R12)

**B. Configuración (`utrr-config`)**
- [x] `keybind-sequence-timeout`: `duration`, la clave, la plantilla, `+show-config` y fuera de `PENDING`, con tests (R13)
- [x] Conflictos por prefijo, con tests (R15)

**C. Aplicación (`utrr-app`)**
- [x] `Settings.sequence_timeout` y `Changes`, con tests (R14)
- [x] El título con el indicador, con tests (R18)
- [x] `Gui`: `Sequencer` en `handle_key`, replay, plazo en `about_to_wait`, foco y recarga (R16, R17, R19)

**Cierre**
- [x] Documentación (`atajos.md`, `configuracion.md`, `utrr.conf`, `memoria.md`) (R21)
- [ ] Comprobación manual en la ventana real
- [ ] Marcar H7.3 como verificada en la spec y `specs/README.md`
- [ ] fmt, clippy, test y CI en verde de cada fase
