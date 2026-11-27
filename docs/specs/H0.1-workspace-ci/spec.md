# Spec H0.1 — Workspace y CI

Historia: [incremento-00-esqueleto.md](../../historias/incremento-00-esqueleto.md#h01-workspace-y-ci)

## Alcance
Workspace Cargo con los 10 crates base, perfil `release` orientado a memoria y CI en GitHub Actions.

## Fuera de alcance
Ventana, winit y wgpu (H0.2). Medición de RSS (requiere ventana, H0.2).

## Requisitos
- **R1** Workspace en la raíz con `members = ["crates/*"]`, edición 2024 y configuración compartida (`workspace.package`, `workspace.lints`).
- **R2** Existen `bamboo-app`, `bamboo-config`, `bamboo-term`, `bamboo-pty`, `bamboo-font`, `bamboo-render`, `bamboo-ui`, `bamboo-input`, `bamboo-shell` y `bamboo-bench`; los no usados solo tienen documentación de propósito.
- **R3** `bamboo-app` produce el binario `bamboo`, que por ahora termina con código 0.
- **R4** Perfil `release`: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- **R5** CI en macOS que ejecuta `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `cargo build` y `cargo test` pasan en macOS | R1–R3 | `cargo build --workspace && cargo test --workspace` | Pasa (local) |
| La CI ejecuta fmt, clippy y test y está en verde | R5 | Mismos 3 comandos en local; el verde real se comprueba en GitHub tras el primer push | Pasa (GitHub Actions, `CI / check`) |
| Existen los 10 crates | R2 | `cargo metadata --no-deps --format-version 1` lista los 10 paquetes | Pasa |
| Perfil release de control de memoria | R4 | `cargo build --release` compila | Pasa |
