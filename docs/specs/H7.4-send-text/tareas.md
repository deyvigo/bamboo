# Tareas H7.4

- [x] Aprobar las decisiones de la spec

**A. Sintaxis (`utrr-input`)**
- [x] `parse_text` con los escapes y los errores, `send_text` en `parse_keybind`, sin `NotAvailableYet`, con tests (R1 a R3, R5)
- [x] `Display` de `SendText` en forma canónica, con tests de ida y vuelta (R4)

**B. Configuración (`utrr-config`)**
- [x] Tests: la línea se aplica, en una secuencia, conflictos por bytes, errores en su línea, `+show-config` con `strip_comment` (R6, R7)
- [x] Plantilla (R7)

**C. Memoria**
- [x] Test de `heap_bytes` con un `send_text` del usuario (R9)

**Cierre**
- [x] Documentación (`atajos.md`, `configuracion.md`, `utrr.conf`, `memoria.md`) (R10)
- [ ] Comprobación manual en la ventana real (R8)
- [ ] Marcar H7.4 como verificada en la spec y `specs/README.md`
- [ ] fmt, clippy, test y CI en verde de cada fase
