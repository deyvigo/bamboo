# Spec H8.5 — Renombrar y reordenar

Historia: [incremento-08-pestanas.md](../../historias/incremento-08-pestanas.md#h85-renombrar-y-reordenar)

**Estado: Verificada**

## Alcance
Una pestaña se renombra **en la propia barra**: con doble clic sobre ella o con `rename_tab` (`cmd+shift+r`) su título se convierte en un campo editable con cursor; `enter` lo confirma y `escape` lo cancela. Un nombre manual tiene prioridad sobre el título automático ([H8.4](../H8.4-tab-titles/spec.md)); un nombre vacío lo quita. Las pestañas se reordenan **arrastrándolas** por la barra.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Acciones para mover la pestaña con el teclado (`move_tab_left`…) | No se hace: la historia pide arrastrar |
| Colocar el cursor o seleccionar con el ratón dentro del campo, o con `shift` y las flechas | No se hace: solo «todo seleccionado» al abrir y `cmd+a` |
| Ver el texto en composición del IME (`Ime::Preedit`) dentro del campo | No se hace: el texto llega al confirmar la composición |
| Guardar los nombres al cerrar Bamboo | [H12](../../historias/incremento-12-release.md) (`window-save-state`) |
| Arrastrar una pestaña fuera de la barra o a otra ventana | No se hace |
| Variable `{name}` en `tab-title-format` | No se hace: el nombre sustituye al título entero |

## Requisitos
**Editor (`bamboo-ui`)**
- **R1** `LineEdit`: un texto de una línea con cursor. Al abrirse trae el texto actual **todo seleccionado** y el cursor al final. Teclas (`EditKey`): texto (se insertan los caracteres que no son de control; con todo seleccionado lo sustituye), `backspace` / `delete` (con todo seleccionado lo borran), flechas izquierda y derecha (quitan la selección; con `alt` por palabras, con `cmd` al principio o al final), `home` / `end`, `cmd+backspace` borra hasta el principio, `alt+backspace` la palabra anterior, `cmd+a` selecciona todo. `enter` confirma y `escape` cancela. Como mucho 256 caracteres, como un título OSC.

**Acción (`bamboo-input`)**
- **R2** `Action::RenameTab` (`rename_tab`, «Edits the name of the active tab in the bar»), después de `goto_tab` en los listados, con `cmd+shift+r` por defecto (`ctrl+shift+r` en Linux). Sale de `LATER_ACTIONS`. No es de `main_screen_only`.

**Barra (`bamboo-render`)**
- **R3** `set_tab_bar` recibe además la edición en curso (pestaña, cursor, todo seleccionado). Esa pestaña muestra el texto que se edita, sin `…`: si no cabe, se desplaza para que el cursor se vea. El cursor es una celda con los colores invertidos (el texto del terminal de fondo); con todo seleccionado no hay cursor y el texto se ve sobre el color atenuado de la barra.

**Aplicación (`bamboo-app`)**
- **R4** **Empezar**: `rename_tab` renombra la activa; un doble clic (dos pulsaciones del botón izquierdo sobre la misma pestaña en menos de `MULTI_CLICK`, 400 ms) renombra esa. Si ya se edita una, no pasa nada.
- **R5** **Editar**: mientras dura, todas las teclas van al campo, ni a la shell ni a los atajos (una secuencia pendiente se cancela al empezar); el texto del IME y `cmd+v` (la primera línea del portapapeles) también. **Termina**: `enter` guarda; `escape` deja el nombre como estaba; un clic fuera del campo (en el terminal, en otra pestaña o en el `+`) guarda y luego hace lo suyo. Si la pestaña se cierra mientras se edita, la edición se pierde.
- **R6** **Nombre**: guardar un texto con algo más que blancos lo pone como nombre de la pestaña, que se ve en lugar del título automático y no cambia con OSC ni con `tab-title-format`. Guardar un texto vacío (o solo blancos) quita el nombre y vuelve el título automático.
- **R7** **Reordenar**: pulsar una pestaña la activa (como hoy); mientras el botón sigue pulsado, al pasar el puntero sobre otra pestaña la arrastrada ocupa su lugar y las de en medio se corren. La activa sigue siendo la misma pestaña. Los títulos con `{index}` se rehacen.
- **R8** `Tabs::move_tab(from, to)` en `bamboo-ui`: mueve una pestaña y la activa sigue a la que era.

**Documentación**
- **R9** Se actualizan `atajos.md`, `interfaz.md`, `memoria.md` y la tabla de specs.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Doble clic o `rename_tab` abre la edición del nombre | R1 a R5 | Tests de `LineEdit` (cada tecla, selección, palabras, control, límite). Tests de `bamboo-input` (atajo, nombre, listados). Tests del dibujo del campo (cursor, selección, desplazamiento, carácter ancho). Manual: doble clic en una pestaña que no es la activa; `cmd+shift+r`; escribir con acentos y con el IME; `escape`; clic en el terminal guarda; `cmd+t` mientras se edita no abre pestaña | Cumplido |
| Un nombre manual tiene prioridad sobre el automático | R6 | Manual: renombrar, hacer `cd` y abrir `vim`: el nombre no cambia; renombrar a vacío vuelve al título automático | Cumplido |
| Reordenar arrastrando | R7, R8 | Tests de `Tabs::move_tab`. Manual: arrastrar la primera al final y la última al principio; la activa sigue siendo la misma; `tab-title-format = {index}: {process}` se renumera | Cumplido |
| Documentación | R9 | `atajos.md`, `interfaz.md`, `memoria.md` | Cumplido |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Cumplido |

## Decisiones
1. **Edición en la propia pestaña** (aprobada por el usuario), en lugar de un diálogo del sistema. Se dibuja con la misma barra y el mismo atlas; el editor es una estructura pura que se prueba sin ventana.
2. **Un clic fuera guarda**, como en Finder y en los navegadores: perder lo escrito por un clic sorprende más que guardarlo.
3. **Reordenar en vivo**: la pestaña cambia de sitio en cuanto el puntero pasa sobre otra, sin dibujarla flotando; no hace falta otra capa en la barra.
4. **El nombre sustituye al título entero** (no hay `{name}`): es lo que hacen Terminal.app, iTerm2 y Ghostty.
5. **La rama sale de `main`** (`feat/rename-reorder-tabs`).
