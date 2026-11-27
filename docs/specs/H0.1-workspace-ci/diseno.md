# Diseño H0.1

- **Un crate por área** según [arquitectura.md](../../arquitectura.md#estructura-del-repositorio); separar pronto evita dependencias circulares y acelera la compilación incremental.
- **Configuración compartida** vía `[workspace.package]`, `[workspace.lints]` y `[workspace.dependencies]` (vacío hasta H0.2) para fijar versiones en un solo sitio.
- **Lints**: `clippy::all = warn` más `-D warnings` en CI; así los avisos se pueden iterar en local pero no entran en `main`.
- **Binario `bamboo`** separado del nombre del crate `bamboo-app`.
- **Perfil release** tal como pide [memoria.md](../../memoria.md#técnicas-por-componente). `panic = "abort"` reduce tamaño; implica que no se usará `catch_unwind`.
- **Toolchain** `stable` fijado en `rust-toolchain.toml`, con rustfmt y clippy.
- **CI solo en macOS** (plataforma principal). Linux se añadirá cuando se aborde esa plataforma.
