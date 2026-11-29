# Spec H12.6 — Cursor sin frames

Historia: [incremento-12-release.md](../../historias/incremento-12-release.md#h126-cursor-sin-frames-posterior-a-la-v01)

**Estado: Verificada** (rama experimental `perf/cursor-layer`: cumple lo esperado)

## Alcance
En macOS, mientras el cursor parpadea sin que pase nada más, lo anima Core Animation en una capa propia sobre la ventana, y Bamboo no presenta frames de Metal. Así la memoria gráfica que hoy se retiene con foco (unos 42 MB) se suelta como sin foco. En cuanto hay actividad, el cursor vuelve a dibujarse en la rejilla como hoy.

## Medida previa
- Con foco y el parpadeo de hoy: **99–101 MB**, 42–45 MB gráficos (H13.3 y una medida en esta rama).
- Con `cursor-blink = false`: **57 MB** con foco, 2 MB gráficos: lo mismo que sin foco.
- Prueba de viabilidad (sin parpadeo en Metal y una capa de Core Animation de una celda que parpadea sola con una `CABasicAnimation`): **53–57 MB** con foco, 2,8 MB gráficos; la capa se ve y parpadea con suavidad.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Linux | Sigue como hoy: presenta un frame por cambio de fase |
| El cursor mientras se escribe, sale texto o se compone (IME) | Como hoy, en la rejilla (decisión 2) |
| `cursor-blink-timeout` | No hace falta si el parpadeo deja de costar memoria |

## Requisitos

**Cuándo lo anima la capa (`bamboo-app`)**
- **R1** El cursor pasa a la capa cuando, con la ventana con foco, el cursor visible y parpadeando, llega el primer cambio a la fase apagada desde la última actividad (lo que hoy reinicia el parpadeo: teclas, salida, foco, cambiar de panel o de pestaña, recargar). Desde ahí Bamboo no despierta para parpadear: no hay temporizador ni frames.
- **R2** No pasa a la capa (y el cursor sigue como hoy) si su celda no se ve entera en su panel: durante la animación de los paneles (H13.1 R18), con texto en composición (H11.5), con el aviso de abajo a la derecha visible, con la vista desplazada al historial o con el cursor fuera de la rejilla.
- **R3** Vuelve a la rejilla con cualquier actividad (R1), al perder el foco, al cambiar el estilo del parpadeo o la forma del cursor, y cuando un frame cambia la celda del cursor, su posición en la ventana o su forma (por ejemplo, al desplazar la vista con la rueda o redimensionar). Al volver, la capa se oculta antes de dibujar el frame con el cursor.

**La capa (`bamboo-app`, macOS)**
- **R4** Una `CAMetalLayer` hija de la capa de la vista, del tamaño de la celda del cursor (dos sobre un carácter ancho, salvo la barra), con la escala de la pantalla y transparente fuera del cursor. Se coloca sin animaciones implícitas.
- **R5** `blink`: la opacidad pasa de 1 a 0 y de 0 a 1 cada 530 ms, de golpe, empezando apagada. `expand`: la altura (el ancho con el subrayado) se encoge hasta 0 desde el centro en 150 ms con una curva suave, queda así hasta los 530 ms, crece en 150 ms y queda entera hasta los 1060 ms; el contenido no se escala, se recorta. Las animaciones se repiten sin fin y no las mueve Bamboo.

**El dibujo (`bamboo-render`)**
- **R6** Mientras el cursor está en la capa, la rejilla dibuja la celda sin cursor. La capa se dibuja una vez al pasar, con el mismo pipeline, atlas y colores que la rejilla: solo lo que pinta el cursor (el bloque con su glifo; los trazos de la barra, el subrayado), sin el fondo ni el glifo de la celda debajo, para que con `background-opacity` menor que 1 no se pinte dos veces.

**Medida**
- **R7** Con foco, en reposo y el cursor parpadeando, el `footprint` queda como sin foco (±3 MB). Se mide con `scripts/script-fp.sh` con `blink` y con `expand`. Si no se consigue, la rama se descarta (decisión 3).

**Documentación**
- **R8** `memoria.md` (la excepción del parpadeo con foco desaparece), `configuracion.md` (el coste de `expand`), la historia y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Lo anima Core Animation, sin frames de Metal | R1–R5 | Tests del renderer de cuándo el cursor no puede ir a la capa (fijo, oculto, sin foco, bajo el aviso, con texto en composición) y de que su generación solo cambia con él; tests de los tiempos de `expand`. Manual (usuario): parpadeo con `blink` y `expand`, escribir, mover el cursor, desplazar con la rueda, dividir y cambiar de panel, redimensionar: en su celda, sin cursores dobles ni restos. CPU en reposo con foco: 0,00 s en 20 s con los dos estilos | Cumplido |
| `footprint` como sin foco | R7 | `footprint` en `release`: 53–57 MB con foco con `blink` y `expand`, 58 MB sin foco en el mismo proceso (antes 101 MB con foco) | Cumplido |
| Se conservan formas, `expand` y colores | R5, R6 | Tests del renderer: la capa dibuja lo mismo que el cursor de la rejilla y transparente el resto (bloque, barra y subrayado, sobre una letra y sobre un carácter ancho), y la rejilla con el cursor en la capa es la de sin cursor. Manual (usuario): se ve igual | Cumplido |
| Documentación | R8 | `memoria.md`, `configuracion.md`, la historia y `specs/README.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido en local; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Una capa de Metal pequeña dibujada con el mismo pipeline** en lugar de una imagen hecha en la CPU, para que el cursor sea idéntico al de la rejilla (glifo, colores, formas).
2. **La capa solo en reposo**: mientras hay actividad, el cursor se dibuja como hoy y no hay dos dibujos que sincronizar. El cambio a la capa ocurre en el primer apagado, así, si la capa aparece un frame antes o después que la rejilla sin cursor, lo que se ve es el cursor apagándose, que es lo que toca. Al volver, la capa se oculta antes del frame con el cursor: como mucho falta un frame el cursor, nunca se ven dos.
3. **Rama experimental**: si R7 no se cumple, o el cursor no se ve igual, la rama se descarta y H12.6 vuelve a la historia.
4. **La rama sale de `main`** (`perf/cursor-layer`).
