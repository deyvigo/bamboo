# Diseño H12.2

Enlaces: [spec](spec.md), [memoria.md](../../memoria.md), [H12.1](../H12.1-latency/spec.md) (`bamboo-bench`), [H8.2](../H8.2-close-tabs/spec.md) (abrir y cerrar pestañas), [H2.2](../H2.2-cursor/spec.md) (parpadeo).

## Dónde se engancha
```
bamboo-bench   memory.rs: fases, phys_footprint (proc_pid_rusage), línea base         R1, R2
                   (parse, format, check), feature `mimalloc`
               main.rs: `memory [--check F | --write F]`
               memory-baseline.txt                                                       R2
.github        ci.yml: bench en release con --check, y bajo leaks --atExit               R3, R4
bamboo-term    tests/lifecycle_memory.rs (dhat)                                          R5
bamboo-app     al cerrar pestañas: malloc_zone_pressure_relief (si la medida ayuda)      R8
```

## Medir el propio proceso
`proc_pid_rusage(getpid(), RUSAGE_INFO_V4, …)` da `ri_phys_footprint`, el mismo número que `footprint`. Se declara a mano (`extern "C"`, una estructura `#[repr(C)]` con los campos de `rusage_info_v4`), sin crates nuevos; es el único `unsafe` del banco.

## La línea base
```
# bamboo-bench memory: phys_footprint in MB, taken on the CI.
base = 4.1
one-session = 4.5
per-session = 0.30
history = 6.2
open-close = 4.6
```
Una fase falla si su valor supera `base × 1,10`. Las fases que son diferencias (`per-session`, `history`) se comparan como diferencias, no como el total del proceso.

## Fugas en la CI
`leaks --atExit -- target/release/bamboo-bench memory` sale con 1 si hay fugas. Las de macOS que no son de Bamboo (si las hay) se excluyen por nombre de biblioteca en un script pequeño (`scripts/leaks-check.sh`), que muestra el informe entero al fallar.
