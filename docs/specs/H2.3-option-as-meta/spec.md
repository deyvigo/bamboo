# Spec H2.3 — `option` como Meta

Historia: [incremento-02-colores-cursor.md](../../historias/incremento-02-colores-cursor.md#h23-option-como-meta)

**Estado: Verificada**

## Alcance
Un ajuste `macos-option-as-alt` decide si `option` envía Meta (`ESC` seguido de la tecla) o compone los caracteres especiales del teclado. Por defecto **no hace nada especial**: `option` compone caracteres (en un teclado español, `option+1` escribe `|`). Con el ajuste activado, las teclas con `option` envían `ESC` + el carácter, para atajos de zsh como `alt+b` y `alt+f`.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Leer `macos-option-as-alt` del `.conf` (aquí es una constante con el valor por defecto) y validar sus valores | Incremento 4 |
| Cambiar el comportamiento de `option` con las flechas y `Backspace` (siguen enviando `ESC b`, `ESC f` y `ESC DEL` con cualquier ajuste, como hasta ahora) | No cambia |
| Protocolos de teclado ampliados (kitty, `modifyOtherKeys`) | Más adelante |

## Requisitos
- **R1** El ajuste tiene cuatro valores: `false` (ninguna tecla es Meta), `left`, `right` y `true` (ambas). El valor por defecto de la aplicación es `false`.
- **R2** Con `false`, `option` no cambia lo que se escribe: se envía el texto compuesto por el teclado (`option+1` → `|`, `option+n` y `n` → `ñ` donde corresponda), igual que antes de esta historia.
- **R3** Con `left`, `right` o `true`, una tecla que produce texto y se pulsa con una tecla `option` que es Meta envía `ESC` seguido del carácter sin componer. Con `left`, `option+b` con el `option` izquierdo envía `ESC b`, y con el derecho se sigue componiendo. `right` es el caso simétrico.
- **R4** Si hay un `option` Meta pulsado, `shift` se respeta (`option+B` envía `ESC B`) y `ctrl` también (`ctrl+option+b` envía `ESC` seguido de `Ctrl+B`).
- **R5** `option` combinado con `cmd` no envía nada, como el resto de combinaciones con `cmd`.
- **R6** Las flechas, `Backspace`, `Enter`, `Tab` y `Escape` no cambian con el ajuste.
- **R7** La decisión de qué teclas son Meta (valor del ajuste y qué teclas `option` están pulsadas) vive en `bamboo-input` como una función pura, sin depender de la librería de ventanas. La aplicación le dice a la ventana qué `option` no debe componer.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| `false` no cambia nada | R1, R2 | Tests de `bamboo-input`: con `false` ninguna combinación es Meta y el texto compuesto pasa tal cual; manual: `option+1` escribe `\|` | Pasa (tests de `bamboo-input`; comprobado a mano en la ventana real) |
| `left`, `right` y `true` eligen la tecla | R1, R3, R7 | Tests de `bamboo-input` de la tabla de valores × `option` izquierdo/derecho/ambos | Pasa (tests de `bamboo-input`) |
| Meta envía `ESC` + carácter | R3, R4 | Tests de `bamboo-input`: `ESC b`, `ESC B`, `ESC` + `Ctrl+B`, y texto de varios bytes | Pasa (tests de `bamboo-input`) |
| `cmd` y las teclas con nombre no cambian | R5, R6 | Tests de `bamboo-input` que ya existen más uno nuevo para `cmd`+`option` | Pasa (tests de `bamboo-input`) |
| Funciona en la ventana real | R2, R3 | Manual con la constante en `left`: `option` izquierdo + `b`/`f` mueve por palabras en zsh y el derecho escribe `\|`; y con la constante en `false`, `option+1` escribe `\|` | Pasa (comprobado por el usuario con `None` y con `Left`) |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones tomadas
1. **Por defecto no hace nada (R1, R2).** El usuario usa un teclado español, donde `option` escribe `|`, `@` y `#`; prefiere el comportamiento normal y activar Meta a propósito. Esto contradice el valor `left` que figuraba en [configuracion.md](../../configuracion.md), que se corrige junto con esta historia.
2. **Configurable aunque aún no haya `.conf` (R1).** El ajuste ya existe como tipo y como función, y la aplicación usa una constante; el incremento 4 solo tendrá que leerlo.
3. **`option+dígito` con Meta activo repite la siguiente tecla (efecto de zsh, no un fallo).** Se envía `ESC 1`, y zsh lo interpreta como `digit-argument`: cada pulsación añade un dígito al contador y la tecla siguiente se repite ese número de veces. Es el comportamiento de cualquier terminal con `option` como Meta; se comprueba con `cat -v` (`^[1`). Quien no lo quiera puede usar el `option` de la otra mano para los símbolos o quitar el atajo con `bindkey -r '\e1'`.
