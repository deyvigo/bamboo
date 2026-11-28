# Tareas H12.1

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec

**A. Medida en la app (`bamboo-app`)**
- [x] `latency.rs`: histograma y muestra pendiente, con tests (R1–R3, R8)
- [x] Engancharlo en `handle_key`, `session_output`, `redraw` y al cerrar (R1–R3)

**B. `bamboo-bench`**
- [x] `bamboo-bench latency`: PTY con `cat`, análisis, `prepare` y dibujo sin ventana (R4)

**C. Medir**
- [x] Medir en la app (zsh y `cat`) y con el banco; anotar en `rendimiento.md` (R5)
- [x] Si p99 de Bamboo ≥ 10 ms: causa y arreglo en la spec, luego el código (R6)

**Cierre**
- [x] Documentación: `rendimiento.md`, `arquitectura.md`, tabla de specs (R7)
- [x] Marcar H12.1 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy, test y CI en verde
