# Spec H8.6 — Actividad

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h86-actividad)

**Estado: Verificada**

## Alcance
Una pestaña en segundo plano que escribe algo se marca con una **línea a lo largo de todo su ancho, en el borde inferior de la barra**, del color de `tab-activity-color`. La marca desaparece al abrir la pestaña. Un comando que termina también la pone: al volver al prompt, la shell escribe.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Distinguir «salida nueva» de «comando terminado» con otra marca | No se hace (decisión 1) |
| Saber que un comando terminó sin salida (integración con la shell, OSC 133) | [Incremento 10](../../historias/incremento-10-zsh.md) |
| Avisar fuera de la ventana (icono del Dock, notificación del sistema) | No se hace |
| Una clave para no marcar nunca | No se hace: con `tab-activity-color` igual al fondo de la barra no se ve |
| Grosor configurable | [H8.8](../../historias/incremento-08-pestanas.md#h88-estilo-de-la-barra) |

## Requisitos
**Configuración (`bamboo-config`)**
- **R1** `tab-activity-color` (`#rrggbb`, recarga en caliente). Sin ella, el color 4 de la paleta (el azul, que sigue al tema). `Config::tab_activity_color()` da el que vale. Sale de la plantilla comentada, como `cursor-color`.

**Barra (`bamboo-render`)**
- **R2** `set_tab_activity(&[bool])` dice qué pestañas tienen la marca y `set_tab_activity_color(Rgb)` su color; la barra solo se reconstruye si algo cambió. Cada pestaña marcada se dibuja con una línea de **2 pt** de alto (redondeada a píxeles, al menos 1) que va de su primera a su última columna, pegada al borde inferior de la barra, opaca aunque la ventana sea translúcida. Se dibuja en una cuarta capa de la barra, con su propio bloque de uniformes y un buffer de una instancia por columna que solo se crea con la primera marca.

**Aplicación (`bamboo-app`)**
- **R3** Una pestaña que no es la activa se marca cuando su sesión escribe algo, **salvo en los 300 ms siguientes a dejar de ser la activa**: al dejarla, el programa puede contestar al aviso de foco (`?1004`) o redibujarse, y eso no es actividad nueva.
- **R4** Al activar una pestaña (clic, atajos, al cerrar otra) se le quita la marca. Abrir, cerrar, reordenar o renombrar no cambia la marca de las demás.

**Documentación**
- **R5** Se actualizan `configuracion.md` (la clave), `interfaz.md`, `docs/ejemplos/bamboo.conf`, `memoria.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Se marca la pestaña que produce salida nueva o termina un comando | R1 a R3 | Tests de `bamboo-config` (defecto con la paleta y con un tema, valor, `+show-config`, plantilla). Tests de la barra (columnas de la línea con varias pestañas, nada sin marcas). Tests de la regla de R3 (gracia de 300 ms, la activa no se marca). Manual: `sleep 3; echo listo` y cambiar de pestaña: a los 3 s aparece la línea; `sleep 3` sin salida también (el prompt); con `vim` abierto en una pestaña, dejarla no la marca; `tab-activity-color = #ff0000` al guardar | Cumplido |
| El indicador desaparece al abrir la pestaña | R4 | Manual: clic, `cmd+2` y `cmd+shift+]` sobre la marcada; cerrar la activa y que se active la marcada | Cumplido |
| Documentación | R5 | `configuracion.md`, `interfaz.md`, `bamboo.conf`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **Una sola marca, una línea bajo la pestaña** (aprobada por el usuario): toda la pestaña, en su borde inferior, con un color configurable. La salida y el fin de un comando se marcan igual.
2. **El fin de un comando se ve por su salida**: al terminar, la shell pinta el prompt. Sin integración con la shell no hay otra señal fiable de un comando que acaba en silencio, y cuando la hay (`ShellExited`) la pestaña se cierra.
3. **Defecto: el color 4 de la paleta**, para que siga al tema como el resto de colores; un color fijo desentonaría con temas claros.
4. **300 ms de gracia al dejar una pestaña** (R3): basta para la respuesta al aviso de foco y el redibujo que provoca, y una salida real que siga se marca igual.
5. **La rama sale de `main`** (`feat/tab-activity`).
