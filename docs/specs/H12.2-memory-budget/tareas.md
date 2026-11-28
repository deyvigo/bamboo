# Tareas H12.2

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. `bamboo-bench memory`**
- [x] Fases y `phys_footprint` (R1)
- [x] Línea base: `--check`, `--write`, con tests (R2)
- [x] Feature `mimalloc` (R10)

**B. CI y fugas**
- [ ] Banco con `--check` en la CI; base tomada de la CI (R2, R3)
- [x] `leaks --atExit` en la CI (R4)
- [x] Test de `dhat` del ciclo de vida del terminal (R5)

**C. Medir y corregir**
- [x] Medidas manuales en la app: arranque, 50 pestañas, historial, abrir y cerrar 100 (R7)
- [x] `leaks` en la app y atribución de las fugas de H8.2 (R6)
- [x] ~~`malloc_zone_pressure_relief` al cerrar pestañas~~: no devuelve nada, descartado (R8)
- [x] Parpadeo con foco con `Immediate` (R9)
- [x] Asignador: comparar y decidir (R10)

**Cierre**
- [x] Documentación: `memoria.md`, historia, tabla de specs (R11)
- [ ] Marcar H12.2 como verificada en la spec, `specs/README.md` y este archivo
- [ ] fmt, clippy, test y CI en verde
