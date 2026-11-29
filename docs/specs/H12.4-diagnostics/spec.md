# Spec H12.4 — Diagnóstico

Historia: [incremento-12-release.md](../../historias/incremento-12-release.md#h124-diagnóstico)

**Estado: Verificada**

## Alcance
Hoy Bamboo escribe su registro (`tracing`) en stderr, a nivel `info`, y `RUST_LOG` añade más. Abierto desde Finder o el Dock no hay terminal y ese registro se pierde, igual que el mensaje de un `panic`. Esta historia añade `BAMBOO_LOG` para elegir el nivel y escribe el registro también en un archivo que se puede adjuntar a un fallo.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| El registro unificado de macOS (`os_log`, Console.app en vivo) | Decisión 2 |
| Informes de fallos automáticos (enviar el registro a algún sitio) | No se pide: nada sale del Mac |

## Requisitos

**Nivel (`bamboo-app`)**
- **R1** `BAMBOO_LOG` elige qué se registra, con la sintaxis que hoy tiene `RUST_LOG`: un nivel (`debug`), objetivos (`bamboo_term::unsupported=debug`) o ambos separados por comas (`info,bamboo_app::latency=debug`). Sin la variable, o vacía, el nivel es `info`.
- **R2** Un valor que no se entiende se avisa en el registro y se ignora (queda `info`), como hoy con `RUST_LOG`.
- **R2b** La clave `log-level` de `bamboo.conf` hace lo mismo con la misma sintaxis, para quien abre Bamboo desde Spotlight o el Dock, donde no hay variables de la shell. Por defecto `info`. Un valor que no se entiende avisa como cualquier línea mal escrita y deja `info`. Se aplica en caliente (al guardar el archivo cambia lo que se registra, sin reiniciar). `BAMBOO_LOG`, si está, gana sobre la clave. El registro dice al arrancar qué nivel usa y de dónde sale (`logging info (log-level)`), y cada cambio de la clave (`now logging debug (log-level)`), escrito antes de aplicarlo para que se vea también al pasar a `warn` u `off`: así se nota si se está editando otro archivo que el que lee Bamboo.
- **R3** `RUST_LOG` deja de leerse (decisión 1): `rendimiento.md`, `integracion-zsh.md` y los comentarios del código pasan a `BAMBOO_LOG`.

**Destino**
- **R4** El registro va siempre a `~/Library/Logs/Bamboo/bamboo.log` (lo lista Console.app, en «Informes de registro»), sin colores. Si stderr es una terminal, va también a stderr, con colores, como hoy.
- **R5** Cada vez que Bamboo arranca, el archivo anterior pasa a `bamboo.previous.log` (se pisa el que hubiera) y se empieza uno nuevo: el registro de una sesión que falló sigue ahí tras volver a abrir.
- **R6** El archivo no pasa de 10 MB: al llegar, se escribe una línea que lo dice y se deja de escribir en él hasta el próximo arranque (stderr sigue). Así `BAMBOO_LOG=trace` no llena el disco.
- **R7** Si la carpeta o el archivo no se pueden crear, Bamboo arranca igual, con el registro solo en stderr, y lo avisa ahí.

**Fallos**
- **R8** Un `panic` se escribe en el registro a nivel `error`, con el mensaje y el sitio del código (`archivo:línea`), antes de seguir como hoy.

**Privacidad**
- **R9** Ningún nivel registra lo que se escribe en la terminal ni lo que muestran los programas: el registro lleva nombres de secuencias (`CSI ? 2027 h`, sin el texto de los `OSC`), rutas de archivos de Bamboo y de fuentes, y medidas. Se revisan los `debug!` y `trace!` existentes. *Revisado*: solo uno lo hacía, el aviso de la fuente de respaldo del sistema, que llevaba el carácter que la pidió (a nivel `info`); ahora lleva solo el nombre de la fuente.

**Documentación**
- **R10** Una sección «Diagnóstico» en `docs/configuracion.md` (la variable, la sintaxis, dónde está el archivo, cómo arrancar con ella desde Finder: `open --env BAMBOO_LOG=debug -a …` o `launchctl setenv`), y los cambios de R3; la historia y la tabla de specs.

**Memoria**
- **R11** El archivo se escribe con un `BufWriter` de 8 KB detrás de un `Mutex`; no hay hilos nuevos ni colas que crezcan. A nivel `info`, unas pocas decenas de líneas por sesión.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `BAMBOO_LOG=debug` activa los logs con `tracing` | R1–R3, R2b | Tests del filtro (sin variable, vacía, nivel, objetivos, mezcla, inválida) y de la clave en `bamboo-config` (valores, error, plantilla). Manual: `log-level = debug` y guardar con Bamboo abierto; `BAMBOO_LOG` gana | Pasa: tests del filtro y de la clave; manual (en caliente, `BAMBOO_LOG` gana, valor inválido) |
| El registro llega aunque no haya terminal | R4–R8 | Tests del archivo (rotación al arrancar, tope de 10 MB con su línea, carpeta imposible) y del texto del `panic`. Manual: abrir `target/release/bamboo` desde Finder con `open --env BAMBOO_LOG=debug`, ver `bamboo.log` en Console.app; cerrar y abrir: `bamboo.previous.log` | Pasa: tests de rotación, tope, carpeta y `panic`; manual sin terminal y en Console.app |
| Privacidad | R9 | Revisión de los `debug!`/`trace!`; manual: `BAMBOO_LOG=trace`, escribir y ejecutar algo, y buscar ese texto en el archivo | Pasa: un mensaje llevaba un carácter de la terminal y se corrigió; manual con `trace` |
| Documentación | R10 | `configuracion.md`, `rendimiento.md`, `integracion-zsh.md`, historia, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Solo `BAMBOO_LOG`, sin `RUST_LOG`**: `RUST_LOG` es de cualquier programa en Rust; si lo tienes exportado para otra herramienta, Bamboo lo heredaría sin querer. Alternativa: leer `RUST_LOG` cuando no hay `BAMBOO_LOG`.
2. **Un archivo en `~/Library/Logs/Bamboo/` en vez del registro unificado de macOS (`os_log`)**: es texto que se abre con cualquier editor o Console.app y se adjunta a un fallo; `os_log` necesita un crate nuevo y filtrar por subsistema con `log show`, y macOS oculta los valores como `<private>`.
3. **El archivo se escribe siempre**, no solo sin terminal: a nivel `info` son pocas líneas por sesión, y así siempre está el de la última vez. Alternativa: solo cuando stderr no es una terminal.
4. **Un archivo anterior y un tope de 10 MB**, sin rotar por días ni comprimir: suficiente para diagnosticar la última sesión y la anterior.
5. **Una clave `log-level` en `bamboo.conf`** (R2b), pedida por el usuario, que abre Bamboo con Spotlight: así no hacen falta `open --env` ni `launchctl setenv`. Se aplica en caliente con la capa `reload` de `tracing-subscriber` (sin hilos ni coste por evento) y `BAMBOO_LOG` gana sobre ella.
6. **La rama sale de `main`** (`feat/diagnostics`).
