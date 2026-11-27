# Diseño H0.3

## Forma del workflow
Dos *jobs* en `.github/workflows/ci.yml`:

```
check  (macos-latest)                    report  (ubuntu-latest, needs: check, if: always())
  fmt                                      descarga el artefacto junit
  clippy                                   publica el reporte en la PR y el check
  nextest (perfil ci) → junit.xml
  cargo test --doc
  sube junit.xml como artefacto
  escribe el job summary
```

- **Por qué dos jobs**: el *job* que ejecuta código del repositorio (`check`) no necesita permisos de escritura sobre la PR; solo el de publicación los tiene (R7). Además, las acciones de publicación más usadas son imágenes de Docker, que no corren en los *runners* de macOS; el *job* `report` va en Ubuntu, que es barato y rápido.
- **`if: always()`** en `report` para que el informe se publique aunque `check` falle (R3). `report` no decide el resultado: si `check` falla, el *workflow* ya es rojo.
- **Permisos**: `check` con `contents: read`; `report` con `contents: read`, `checks: write` y `pull-requests: write`.

## nextest
- Se instala con `taiki-e/install-action` (binario precompilado, R9).
- Perfil `ci` en `.config/nextest.toml` con `[profile.ci.junit] path = "junit.xml"`, sin reintentos (un test inestable debe verse, no ocultarse) y mostrando todos los resultados al final.
- `nextest` ejecuta cada test en su proceso. Hay que comprobar que no rompe los tests de `bamboo-pty`, que lanzan shells y comprueban procesos huérfanos, ni los de GPU: se ejecutan en local con nextest antes de tocar la CI.
- `nextest` no ejecuta los tests de documentación (R2): se mantiene `cargo test --workspace --doc`. Hoy son 0, pero así no se pierden si se añaden.

## Publicación
Candidatas para el reporte de la PR:

| Acción | Comentario en la PR | Check con detalle | Notas |
|---|---|---|---|
| `EnricoMi/publish-unit-test-result-action` | Sí, se actualiza solo | Sí | Muestra la diferencia con la rama base; hace falta `checks: write` y `pull-requests: write`. |
| `dorny/test-reporter` | No (solo check) | Sí | Para forks necesita un segundo *workflow*. |
| `mikepenz/action-junit-report` | Opcional | Sí | Más configurable, menos pulida. |

Propuesta: `EnricoMi/publish-unit-test-result-action`, porque cubre R5 y R6 con una sola acción, incluido el comentario que se actualiza. Confirmado leyendo su README: la versión estable es `v2.26.0` y se fija con esa etiqueta; el patrón con un *job* aparte y `needs:` es el que recomienda; la acción por defecto corre en Ubuntu (hay una variante `/macos` sin Docker que no hace falta); los parámetros son `files`, `comment_mode`, `check_name` y `job_summary` (por defecto `true`); y los permisos son `checks: write` y `pull-requests: write`, más `contents: read` e `issues: read` en repositorios privados. Que la etiqueta `v2.26.0` exista tal cual se confirma con la primera ejecución real.

El *job summary* (R5) lo escribe la propia acción de publicación (`job_summary` es `true` por defecto), así que no hace falta un paso propio.

## Los tests corren aunque fmt o clippy fallen
Los pasos de tests y de subida llevan `if: ${{ !cancelled() }}`: si `clippy` falla, los tests se ejecutan igualmente y la PR muestra todos los problemas a la vez. El resultado no cambia (el *job* queda rojo igual). Si falla la compilación no hay JUnit; el artefacto se sube con `if-no-files-found: ignore` y `report` puede quedar en rojo también, sin añadir información.

## Tests omitidos por falta de GPU
Los tests de dibujado fuera de pantalla se saltan solos con un mensaje si no hay adaptador y terminan en verde: para `nextest` son tests pasados. No se distinguen de los que sí dibujaron. Si importa saber si en la CI se ejecutaron de verdad, se añade más adelante una etiqueta o un contador (fuera de alcance aquí).

## Alternativas descartadas
- **Solo `$GITHUB_STEP_SUMMARY` con un script propio**: sin comentario en la PR ni detalle de fallos; habría que mantener el script.
- **`cargo test` con salida JSON**: es inestable (solo en *nightly*) y no es JUnit.
- **Un único job en macOS con la acción de publicación**: las acciones basadas en Docker no corren en macOS y obligaría a dar permisos de escritura al *job* que ejecuta el código.
- **Cobertura y tendencias ahora**: más alcance del necesario para empezar; se pueden añadir sobre este mismo informe.

## Riesgos
- **Nombres y parámetros de las acciones**: pueden diferir de lo esperado; se verifican con una ejecución real antes de dar nada por hecho.
- **Permisos**: si el repositorio restringe por defecto el `GITHUB_TOKEN`, hay que declarar los permisos explícitamente por *job* (ya previsto).
- **Duración**: un *job* más suma el arranque de un *runner*; se mide (R9).

## Duración medida (R9)
Una muestra de cada, en `macos-latest`:

| Run | Job `check` | Job `report` | Total |
|---|---|---|---|
| `main` antes del cambio (merge de la PR #7) | 51 s | no existía | 53 s |
| PR de H0.3 (db8ecd6) | 24 s | 14 s | 44 s |

El `report` añade unos 14 s, pero el total no sube. La diferencia en `check` no se debe solo a nextest: el run de `main` pudo tener la caché de `rust-cache` fría o más cola en el *runner* (GitHub avisa de que los jobs de macOS arm64 pueden tardar más en empezar), y las ejecuciones en rama reutilizan la caché. La conclusión es "no se nota un aumento", no "nextest es más rápido".

## Aviso de Node 20
Las ejecuciones muestran que `actions/upload-artifact@v4` usa Node 20, que está obsoleto y se fuerza a Node 24. Es solo una advertencia; subir las acciones de artefactos a una versión más reciente queda como mantenimiento aparte, leyendo su documentación antes de fijar la versión.
