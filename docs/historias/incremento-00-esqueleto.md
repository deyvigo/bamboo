# Incremento 0 — Esqueleto

**Demo**: `cargo run` abre una ventana nativa con el color de fondo por defecto.

**Depende de**: nada.

## Historias

### H0.1 Workspace y CI
Como desarrollador, quiero un workspace Cargo con los crates base y CI para iterar con seguridad.
- **CA**: `cargo build` y `cargo test` pasan en macOS.
- **CA**: la CI ejecuta `cargo fmt --check`, `clippy -D warnings` y `test`, y está en verde.
- **CA**: existen los crates `bamboo-app`, `bamboo-config`, `bamboo-term`, `bamboo-pty`, `bamboo-font`, `bamboo-render`, `bamboo-ui`, `bamboo-input`, `bamboo-shell` y `bamboo-bench` (los no usados aún, vacíos).

### H0.2 Ventana nativa
Como usuario, quiero abrir Bamboo y ver una ventana con fondo de color que respete HiDPI y se pueda redimensionar.
- **CA**: ventana creada con winit y superficie wgpu (Metal).
- **CA**: el contenido es nítido en pantallas Retina y se actualiza al mover la ventana entre pantallas con distinto factor de escala.
- **CA**: cerrar la ventana termina el proceso con código 0 y sin errores.

### H0.3 Reporte de tests en la CI
Como desarrollador, quiero ver en cada PR cuántos tests pasaron, fallaron o se omitieron, y cuáles, sin abrir el log de la CI.
- **CA**: cada ejecución de la CI muestra un resumen de tests (totales y fallos) en la página del run.
- **CA**: cada PR muestra el resultado de los tests y los tests que fallan, con su mensaje.
- **CA**: la CI sigue ejecutando fmt, clippy y los tests con los mismos criterios de fallo que antes.

## Control de memoria
- Perfil `release` con `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- Registrar el RSS base en [memoria.md](../memoria.md). **Objetivo: ≤ 32 MB** (medido 31 MB; ver la nota en [memoria.md](../memoria.md#registro-de-rss-por-incremento)).
