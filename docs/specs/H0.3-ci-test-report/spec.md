# Spec H0.3 — Reporte de tests en la CI

Historia: [incremento-00-esqueleto.md](../../historias/incremento-00-esqueleto.md#h03-reporte-de-tests-en-la-ci)

**Estado: Verificada**

## Alcance
La CI ejecuta los tests con `cargo-nextest`, genera un informe JUnit XML y lo publica de dos formas: un resumen en la página del run y un reporte en la PR (comentario y *check* con los totales y los tests que fallan). Los criterios de fallo de la CI no cambian.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Cobertura de código (`cargo-llvm-cov`, Codecov) | Más adelante, si hace falta |
| Histórico y tendencias de tests entre ejecuciones | Más adelante; GitHub Actions no lo da de forma nativa |
| Reporte de la medición de memoria (`footprint`) en la PR | Incremento 12 |
| Soporte de PRs desde forks (el token es de solo lectura y no puede comentar) | No aplica: el repositorio no recibe PRs externas por ahora |

## Requisitos
- **R1** Los tests del workspace se ejecutan con `cargo nextest run --workspace` en el perfil `ci`, definido en `.config/nextest.toml`, que escribe un informe JUnit XML.
- **R2** Los tests de documentación (`cargo test --doc`) se siguen ejecutando, porque `nextest` no los ejecuta.
- **R3** El resultado de la CI (verde o rojo) no cambia: falla si falla fmt, clippy, algún test o algún test de documentación. El informe se publica aunque los tests fallen.
- **R4** El informe JUnit se guarda como artefacto del run, con retención corta.
- **R5** El resumen de tests aparece en la página del run (*job summary*) con pasados, fallados y omitidos.
- **R6** En una PR, un comentario y un *check* muestran los totales y, si los hay, los tests que fallan con su mensaje. El comentario se actualiza en cada push en lugar de añadir uno nuevo.
- **R7** La publicación usa los permisos mínimos y solo en el *job* que publica; el *job* que ejecuta los tests no escribe en la PR.
- **R8** Un test omitido por falta de GPU (los de dibujado fuera de pantalla) no cuenta como fallo y aparece en el informe como pasado u omitido, nunca como error.
- **R9** El tiempo añadido a la CI es pequeño: la instalación de `nextest` usa un binario precompilado y el resto del *job* mantiene la caché de `rust-cache`.

## CA → verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Cada run muestra un resumen de tests | R1, R4, R5 | Una ejecución real de la CI en la rama: el *job summary* lista los totales y el artefacto con el JUnit existe | Pasa (run real: el *check* "Test results" y el comentario muestran 186 tests, 7 suites y 13 s; el artefacto `junit.xml` existe) |
| Cada PR muestra el resultado y los fallos con su mensaje | R6, R7 | PR real: aparece el comentario con los totales; con un test que falla a propósito en una rama de prueba, el comentario y el *check* lo nombran con su mensaje; en un push posterior el comentario se actualiza | Pasa (PR real: comentario con los totales y la comparación con la base; PR de prueba con un test que falla a propósito: el comentario marca 1 fallo, el *check* nombra `probe_failing_on_purpose` y su salida completa muestra el mensaje, la ubicación y los valores) |
| Mismos criterios de fallo que antes | R2, R3, R8 | En la rama de prueba, un test que falla pone la CI en rojo y el informe se publica igualmente; un `fmt` roto y un aviso de `clippy` siguen fallando; sin cambios, la CI queda en verde | Pasa (con el test que falla, `check` queda en rojo y `report` en verde publica el informe; sin cambios, todo en verde. No se probó un `fmt` roto ni un aviso de `clippy` en la CI: no cambian en este diseño) |
| Tiempo de CI | R9 | Duración del run frente a la de `main` antes del cambio, anotada en el diseño | Pasa (`main` antes: `check` 51 s y 53 s en total; con el cambio: `check` 24 s, `report` 14 s y 44 s en total; una muestra de cada, ver el diseño) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` en local y CI en verde | Pasa (fmt, clippy y tests en local y CI en verde) |
