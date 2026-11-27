# Tareas H0.3

- [x] Probar `cargo nextest run --workspace` en local, incluidos los tests de `bamboo-pty` y de dibujado (R1, R8). 186/186 y `bamboo-pty` 8/8 sin fallos
- [x] `.config/nextest.toml` con el perfil `ci` y el informe JUnit (R1)
- [x] `ci.yml`: ejecutar con nextest, `cargo test --doc`, subir el artefacto (R1–R4)
- [x] `ci.yml`: job `report` con permisos mínimos y publicación en la PR (R5–R7)
- [x] Verificar la acción elegida leyendo su documentación y fijar su versión (R6)
- [x] Rama de prueba con un test que falla a propósito: CI roja e informe publicado (R3, R6)
- [x] Medir la duración frente a `main` y anotarla en el diseño (R9)
- [x] fmt, clippy, test y CI en verde (todos)
