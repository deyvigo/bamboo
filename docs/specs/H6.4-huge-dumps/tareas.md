# Tareas H6.4

- [x] Aprobar las decisiones de la spec

**A. Reparto del terminal (`bamboo-app`)**
- [x] `Shared` con `lock()` para la interfaz (`ui_waiting`) y `lock_for_parser()` para el lector, con el test de espera acotada sobre 100 MB (R1, R2)
- [x] Parsear en trozos de 8 KB en `spawn_shell`, con tests de secuencias partidas en cada posición (R1, R3)
- [x] Test de `dhat` de que no se asigna por lectura (R4)

**B. Frames (`bamboo-render`)**
- [x] Elegir `PresentMode::Fifo` de forma explícita, con test de la elección (R5)
- [x] Revisar que `present()` queda fuera del bloqueo (R6)

**Cierre**
- [x] `scripts/dump.sh` (R8)
- [x] Comprobación manual de R7
- [x] Documentación (`memoria.md`, `arquitectura.md`) (R9)
- [x] Marcar H6.4 como verificada en la historia, la spec y `specs/README.md`
- [x] fmt, clippy, test y CI en verde
