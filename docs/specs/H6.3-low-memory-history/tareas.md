# Tareas H6.3

- [x] Aprobar las decisiones de la spec

**A. Almacén (`bamboo-term`)**
- [x] Añadir `lz4_flex` al workspace y a `bamboo-term` (decisión 3)
- [x] `pack` y `unpack` con la ida y vuelta, con tests (R1, R2)
- [x] `History` en bloques: cerrar a las 128 filas, índice por bloque, `skip` y tope en líneas, con los tests de H6.1 sin cambios y otros en medio de un bloque (R1, R4)
- [x] La caché de 2 bloques y `release_cache`, con tests (R3, R6)
- [x] `limit`, `bytes` y `Terminal::set_scrollback_limit` / `history_bytes`, con tests (R5, R7)
- [x] Actualizar `history_memory.rs` a lo que cuesta ahora y el test de 10 000 × 200 de `dhat` (R10)

**B. Configuración (`bamboo-config`, `bamboo-app`)**
- [x] `scrollback-limit`: `Config`, tamaño con unidades, plantilla, `+show-config` y fuera de `PENDING`, con tests (R8)
- [x] `Settings`, `Changes` y `app.rs`: aplicarlo en caliente, con tests (R9)

**Cierre**
- [x] Documentación (`configuracion.md`, `memoria.md`, `arquitectura.md`, `bamboo.conf`) (R11)
- [x] `scripts/scroll.sh` para recorrer un historial grande con `scrollback-limit` bajo
- [x] `footprint` de H6.2 y H6.3, medido por el usuario
- [x] Comprobación manual
- [x] Marcar H6.2 y H6.3 como verificadas en las historias, las specs y `specs/README.md`
- [x] fmt, clippy, test y CI en verde de cada fase
