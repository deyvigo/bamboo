# Tareas H7.2

- [x] Aprobar las decisiones de la spec

**A. Sintaxis y tabla (`utrr-input`)**
- [x] Teclas y modificadores: tabla de nombres, analizador y forma canónica, con tests de ida y vuelta (R1 a R3, R5)
- [x] Acciones, argumentos, sugerencias y `KeybindError`, con tests (R4, R10)
- [x] `Directive`, `with_directives` y migrar los tests de `with_user` (R6 a R9)

**B. Configuración (`utrr-config`)**
- [x] `Config.keybinds`, la clave `keybind` fuera de `PENDING`, reset y `+show-config`, con tests (R6, R8, R14)
- [x] Avisos con el motivo y las acciones ignoradas, con tests (R4, R10)
- [x] Conflictos entre líneas, con `include`, con tests (R11)
- [x] Plantilla (R14)

**C. Aplicación (`utrr-app`)**
- [x] `Settings.keybinds`, `Changes.keybinds` y `Gui` lee la tabla de `Settings`, con tests (R12, R13)

**Cierre**
- [x] Documentación (`atajos.md`, `configuracion.md`, `utrr.conf`, `memoria.md`) (R15)
- [ ] Comprobación manual en la ventana real
- [ ] Marcar H7.2 como verificada en la spec y `specs/README.md`
- [ ] fmt, clippy, test y CI en verde de cada fase
