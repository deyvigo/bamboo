# Tareas H5.4

- [x] Aprobar las decisiones de la spec
- [x] `scripts/boxes.sh` para probar a mano las líneas, los bloques y Powerline

**Dibujo (`bamboo-font`)**
- [x] `lines.rs`: la tabla de brazos y las líneas rectas, mixtas y dobles, con tests de píxeles (R2, R5, R8)
- [x] Discontinuas, redondeadas y diagonales, con tests (R6, R7)
- [x] Bloques y sombras, con tests (R9, R10)
- [x] Separadores de Powerline, con tests (R11)
- [x] `Font::shape` y `blit` usan `lines` y no abren respaldos para esos caracteres, con tests (R1, R4)

**Renderer**
- [x] Tests con la GPU: color del texto, mismo píxel en negrita y cursiva, sin costuras en la rejilla y sin reconstruir al refrescar (R2, R3, R12)

**Cierre**
- [x] Documentación (`tipografia.md`), comprobación manual y `footprint` (R12, R13)
- [x] fmt, clippy, test y CI en verde

**Para la H5.5:** repetir la comprobación manual de `scripts/boxes.sh` con otro `line-height`, cuando la clave se aplique. Hecho en la fase B de la H5.5: sin costuras.
