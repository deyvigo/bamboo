# Spec H11.5 — Texto en composición

Historia: [incremento-11-comodidades.md](../../historias/incremento-11-comodidades.md#h115-texto-en-composición)

**Estado: Verificada**

## Alcance
Hoy Bamboo solo atiende el texto que el sistema da por terminado (`Ime::Commit`, H1.1): al pulsar una tecla muerta (`´` en un teclado español) no se ve nada hasta pulsar la segunda tecla, y entonces aparece `á` de golpe. En otras apps de macOS, mientras tanto se ve el `´` subrayado, avisando de que la siguiente tecla se combina con él. Esta historia dibuja ese texto en composición (`Ime::Preedit`): el de las teclas muertas y el de los métodos de entrada de chino, japonés o coreano, en el terminal y en los campos de texto.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Subrayar por segmentos o resaltar el segmento activo de una composición japonesa | winit 0.30 da el texto y un cursor, no los segmentos |
| Enviar la composición al programa antes de terminarla | Ningún terminal lo hace: el programa recibe el carácter final |
| Linux | Lo mismo debería funcionar con winit, pero solo se prueba en macOS |

## Requisitos

**Terminal (`bamboo-app`, `bamboo-render`)**
- **R1** Mientras el sistema compone texto, se dibuja en la posición del cursor del terminal, encima de lo que haya en esas celdas, con el color del texto por defecto sobre el fondo del terminal y **subrayado** (decisión 1). No se escribe en la rejilla, ni en el historial, ni se envía a la shell: al terminar llega el `Ime::Commit` de siempre, y al cancelar (`escape`, borrar la tecla muerta) desaparece sin dejar nada.
- **R2** El cursor se dibuja donde el sistema dice dentro de la composición (normalmente, al final), con la forma configurada. Un carácter ancho de la composición ocupa dos celdas. Lo que no cabe hasta el final de la fila no se ve: no pasa a la fila siguiente (decisión 4).
- **R3** La composición se quita al cambiar de pestaña o de ventana, al perder el foco y cuando el sistema la cancela, sin dejar nada en la shell. Pulsar `cmd` durante una composición la cancela, para que el atajo que sigue (`cmd+shift+]`) funcione a la primera: si no, el sistema usaría esa tecla para terminar la composición. Si la vista está desplazada por el historial, la composición se dibuja igual en el cursor, que es donde estaría (como el texto que se escribe); si el cursor no se ve, no se ve.
- **R4** La ventana de candidatos del IME (chino, japonés) se coloca bajo la celda del cursor (decisión 3).

**Campos (`bamboo-app`, `bamboo-render`)**
- **R5** En los campos de renombrar una pestaña o una ventana (H8.5, H9.4) y en el de búsqueda (H11.1), la composición se ve en el cursor del campo, subrayada, entre el texto de antes y el de después, y no cambia el texto del campo hasta que llega el `Ime::Commit` (decisión 2). En la búsqueda no se busca mientras se compone.

**Documentación**
- **R6** Se actualizan `atajos.md` (nota de las teclas muertas), `interfaz.md` y la tabla de specs.

**Memoria**
- **R7** El estado es el texto en composición (como mucho lo que el sistema mande, en la práctica unos pocos caracteres) y su cursor. Sin buffers nuevos de GPU: las celdas del cursor se reconstruyen como las de cualquier fila que cambia.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| La tecla muerta se ve subrayada en el cursor y desaparece al componer | R1–R4 | Tests de `bamboo-render`: con una composición, las celdas del cursor llevan su texto subrayado y el cursor está en su sitio; sin ella, el frame es el de antes; un carácter ancho; el corte al final de la fila. Manual: `´` y luego `a` en zsh; `´` y `escape`; `´` y cambiar de pestaña; japonés (Hiragana) con candidatos junto al cursor; dentro de `vim` en modo inserción | Pasa (tests de `bamboo-render`) y manual; el IME japonés no se probó a mano |
| Igual en los campos | R5 | Tests del dibujo del campo con composición. Manual: `cmd+shift+r` y `´a`; `cmd+f` y `´a` | Pasa (tests de `tab_bar.rs` y `composing.rs`) y manual |
| Documentación | R6 | `atajos.md`, `interfaz.md`, tabla de specs | Hecho |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | fmt, clippy y test en verde; CI al subir |

## Decisiones (aprobadas por el usuario)
1. **Encima de las celdas del cursor y subrayada**, como en Terminal.app, iTerm2 o Ghostty: el texto de la derecha queda tapado mientras dura (normalmente una celda). Alternativa: desplazar el resto de la fila a la derecha, que obliga a redibujar la fila entera y no lo hace casi ningún terminal.
2. **También en los campos** de renombrar y de búsqueda, que hoy tampoco la muestran (H8.5 lo dejó fuera). Alternativa: solo en el terminal.
3. **La ventana de candidatos junto al cursor** (`set_ime_cursor_area`), que hoy sale en una esquina de la ventana. Es una línea por cada movimiento del cursor.
4. **Cortada al final de la fila**, sin pasar a la siguiente. Una composición larga cerca del borde se ve a medias, pero el sistema la sigue mostrando entera en su ventana de candidatos.
5. **La rama sale de `main`** (`feat/ime-preedit`).
