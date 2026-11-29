# Tareas H12.6

Spec: [spec.md](spec.md) · Diseño: [diseno.md](diseno.md)

- [x] Aprobar las decisiones de la spec
- [x] Prueba de viabilidad: una capa de Core Animation que parpadea sola, 53–57 MB con foco

**A. Render**
- [x] `CURSOR_ONLY` en el shader; rejilla sin cursor; dibujo de la capa; rectángulo; tests (R2, R6)
- [x] Superficie de wgpu sobre la capa (R4)

**B. App**
- [x] `cursor_layer.rs`: crear, mostrar con la animación, ocultar (R4, R5)
- [x] Pasar a la capa y volver; tests (R1–R3)

**Cierre**
- [x] Medida con `footprint` (R7): 53–57 MB con foco, 58 sin foco
- [x] Comprobación manual
- [x] Documentación (R8)
- [x] Marcar H12.6 como verificada en la spec, `specs/README.md` y este archivo
- [x] fmt, clippy y test en local; CI al subir
