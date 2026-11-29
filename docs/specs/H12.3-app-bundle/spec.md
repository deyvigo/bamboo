# Spec H12.3 — Instalación

Historia: [incremento-12-release.md](../../historias/incremento-12-release.md#h123-instalación)

**Estado: Verificada**

## Alcance
Bamboo se instala como una aplicación de macOS, `Bamboo.app`, con su icono. Un script la construye y la firma, y opcionalmente la copia a `/Applications`. Con el `.app` se comprueba lo que el binario suelto no permitía probar: abrir Bamboo desde Spotlight, el Finder u `open -a` (H12.5 R6), los paneles y el presupuesto de memoria.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Firma Developer ID y notarización | Cuando haya cuenta de Apple Developer; el script ya acepta la identidad (decisión 1) |
| DMG para compartir | Con la firma Developer ID (decisión 4) |
| Binario universal (Intel) | No previsto; el `.app` es para Apple Silicon |
| Terminfo propio (`TERM=bamboo`) | Trabajo futuro (decisión 3) |
| Actualizaciones automáticas, Homebrew | No previsto |
| Linux (paquetes) | No previsto en la v0.1 |

## Requisitos

**Icono**
- **R1** `icon/Bamboo.icns` sale de `icon/bamboo.svg` con `scripts/icon.sh`, solo con herramientas del sistema: QuickLook dibuja el SVG, `scripts/icon-mask.swift` lo recorta a un cuadrado redondeado de 824 px centrado en 1024 (la rejilla de iconos de Apple, con el margen transparente) y `sips` e `iconutil` hacen los tamaños de 16 a 1024. El `.icns` se guarda en el repositorio, así que construir el `.app` no depende de regenerarlo.

**Paquete**
- **R2** `scripts/bundle.sh` construye el binario `release` y arma `target/Bamboo.app`: `Contents/MacOS/bamboo`, `Contents/Resources/Bamboo.icns` y un `Info.plist` con nombre `Bamboo`, identificador `dev.bamboo.Bamboo`, la versión del `Cargo.toml`, categoría de herramientas de desarrollo, macOS 13 como mínimo, alta resolución y cambio automático de GPU (usa la integrada).
- **R3** Sin `BAMBOO_SIGN_IDENTITY` se firma *ad hoc* (`codesign -s -`). Con ella, con esa identidad, el *hardened runtime* y sello de tiempo. En los dos casos se verifica la firma (`codesign --verify --strict`).
- **R4** `--install` copia el paquete a `/Applications/Bamboo.app`, sustituyendo el anterior, y avisa si Bamboo está abierto (hay que cerrarlo con `cmd+q` para usar el nuevo).
- **R5** Los scripts de integración de zsh van dentro del binario (`include_str!`, desde H10.x) y se escriben en el directorio de recursos al arrancar, como hasta ahora: no hacen falta archivos sueltos en el paquete.

**Comportamiento dentro del `.app`** (manual)
- **R6** Abierto desde el Finder, Spotlight, el Dock u `open -a Bamboo`: una ventana con la shell del usuario (`$SHELL`), que arranca en `~` (H10.2) con un `PATH` de shell de login, y el icono en el Dock y en el selector de apps.
- **R7** H12.5 R6: con Bamboo abierto sin ventanas, abrirlo otra vez (Spotlight, Finder, `open -a`) abre una ventana; con ventana, la trae al frente. En ningún caso hay un segundo proceso.
- **R8** Los paneles, las pestañas, la barra lateral y el parpadeo sin frames (H12.6) funcionan igual que con el binario suelto.
- **R9** Presupuesto de memoria medido en el `.app`: arranque y 50 pestañas, con y sin foco (`memoria.md`, fila pendiente de H12.3).

**Documentación**
- **R10** `README.md` (cómo construir e instalar), `configuracion.md` (dónde lee la configuración el `.app`), `memoria.md`, la historia (criterio del terminfo), la tabla de specs y el `roadmap.md`.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `Bamboo.app` firmada con su icono | R1–R4 | `scripts/bundle.sh --install`: 6,8 MB, `codesign -dv` da `dev.bamboo.Bamboo`, firma *ad hoc*, arm64; `plutil -lint` pasa; el icono recortado tiene las esquinas transparentes. Manual (usuario): el icono en el Dock, el Finder y `cmd+tab` | Cumplido |
| Scripts de integración en el paquete | R5 | Van en el binario; manual (usuario): la integración funciona en el `.app` | Cumplido |
| Terminfo | — | Decisión 3: se mantiene `xterm-256color`; criterio de la historia ajustado | Cumplido |
| Abrir y reabrir sin segundo proceso | R6, R7 | `open -a` dos veces: un solo proceso, la shell en `~`. Manual (usuario): X roja y reabrir desde Spotlight y el Finder, con y sin ventana | Cumplido |
| Todo funciona en el `.app` | R8 | Manual (usuario): paneles, pestañas, barra lateral, parpadeo, con la configuración en `~/.config/bamboo/bamboo.conf` | Cumplido |
| Presupuesto de memoria | R9 | `scripts/script-fp.sh` (usuario): 1 pestaña 64 / 64 MB, 50 pestañas 71 / 71 MB (con / sin foco), 0,14 MB por pestaña; el arranque supera los 40 MB por el `IOSurface` de una ventana grande (31 MB); ver `memoria.md` | Cumplido, con la nota del `IOSurface` |
| Documentación | R10 | `README.md`, `configuracion.md` (dónde lee la configuración el `.app`), `memoria.md`, la historia, H12.5, la tabla de specs y `roadmap.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido en local; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Firma *ad hoc* por ahora**: no hay identidad de Apple Developer en este Mac. Funciona aquí sin avisos; en otro Mac hace falta permitirla una vez en Ajustes del Sistema › Privacidad y seguridad (desde macOS 15, el clic derecho › Abrir ya no basta). El script acepta un Developer ID en `BAMBOO_SIGN_IDENTITY` para cuando lo haya.
2. **El icono con la forma de macOS**: recortado a la rejilla de Apple en lugar del cuadrado a sangre del SVG, que en macOS 26 se vería metido en un marco gris.
3. **Sin terminfo propio**: Bamboo usa `TERM=xterm-256color`, que tienen todos los sistemas (y los servidores por SSH). Un `bamboo` propio queda como trabajo futuro; el criterio de la historia se ajusta.
4. **Script e instalación en `/Applications`, sin DMG**: sin firma de Apple, un DMG solo serviría con el paso de Gatekeeper; llega con el Developer ID.
