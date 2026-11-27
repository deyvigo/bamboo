# Spec H4.3 — Errores claros

Historia: [incremento-04-config.md](../../historias/incremento-04-config.md#h43-errores-claros)

**Estado: Verificada**

## Alcance
Hoy un error en el archivo `.conf` solo sale en el registro de `tracing`, que casi nadie mira. Esta historia lo hace visible y más útil:
- `bamboo +validate-config` comprueba el archivo sin abrir la ventana y da `archivo:línea: mensaje` por cada error.
- La ventana avisa en su título mientras la configuración tenga errores, al arrancar y en cada recarga (H4.2), y vuelve al título normal cuando se corrigen.
- Un nombre de clave mal escrito propone la clave que se parece.
- El resto de la configuración se sigue aplicando, como ya hace desde H4.1.

## Fuera de alcance
| Qué | Dónde |
|---|---|
| Un aviso dibujado dentro de la ventana (barra o *toast*) o un diálogo del sistema | Cuando haya interfaz propia (pestañas, incremento 8); decisión 1 |
| Avisar de las claves que necesitan reinicio | La primera clave que lo necesite (decisión 5 de H4.2) |
| Avisar en `+validate-config` de las claves documentadas que Bamboo aún no aplica | No se hace; decisión 3 |
| Errores de `include` y de `theme` (ruta que no existe, ciclo, tema desconocido) | H4.4 |
| `+list-fonts`, `+list-actions` y `+list-keybinds` | Sus historias |
| Mensajes traducidos | No hay: todo el texto de la aplicación es inglés |

## Requisitos

**Mensajes**
- **R1** Todo error dice qué clave falla y por qué, y el de un valor dice qué acepta la clave, sacado del mismo texto que la plantilla (`Accepts:`), de modo que no puede divergir. Ejemplos: ``line 3: `font-size` expects a number from 4 to 128, found `big` `` o ``line 7: `cursor-style` expects block, bar or underline, found `line` ``.
- **R2** Una clave desconocida que se parece a una clave que Bamboo aplica propone esa clave: ``line 4: unknown key `font-sze`; did you mean `font-size`?``. Se parece si la distancia de edición es como mucho 2 (y menor que la mitad de la longitud del nombre). Sin parecido, el mensaje no propone nada. Las claves documentadas que Bamboo aún no aplica siguen ignorándose sin aviso, y no se proponen.
- **R3** Una línea sin `=` dice que se esperaba `clave = valor`; si la línea tiene `:` y no `=` (por ejemplo `font-size: 14`) añade que se usa `=`.

**`bamboo +validate-config`**
- **R4** `bamboo +validate-config` lee la configuración por el orden de búsqueda de H4.1 y `bamboo +validate-config RUTA` valida ese archivo. No abre ventana ni lanza una shell.
- **R5** Cada error sale en la salida de errores como `RUTA:LÍNEA: mensaje` (o `RUTA: mensaje` si es del archivo entero, por ejemplo uno ilegible), una línea por error, en el orden del archivo. En la salida estándar sale una línea de resumen: ``RUTA: valid`` sin errores, ``RUTA: N errors`` (``1 error``) con ellos, y ``no configuration file found; the defaults apply`` si ningún archivo existe.
- **R6** El código de salida es 0 sin errores, 1 con errores o con un archivo que no se puede leer o que no existe cuando se pasó `RUTA`, y 2 si el uso es incorrecto (más de un argumento o una opción que empieza por `-`). Sin archivo en el orden de búsqueda es 0: es una configuración válida.
- **R7** Un `$BAMBOO_CONFIG` que apunta a un archivo que no existe cuenta como error de la configuración (como avisa H4.1 R1) y sale en el mismo formato.

**Aviso en la ventana**
- **R8** Mientras la configuración en uso tenga errores, el título de la ventana es ``Bamboo: configuration error, line N: MENSAJE`` si hay uno, y ``Bamboo: N configuration errors (run bamboo +validate-config)`` si hay varios. Sin errores es `Bamboo`, como hoy.
- **R9** El título se pone al crear la ventana y se vuelve a calcular en cada recarga que lee un archivo: aparece al introducir un error y desaparece al corregirlo, sin reiniciar. Una recarga que no encuentra archivo (H4.2 R5) no cambia el título. El título solo se escribe en la ventana cuando cambia.
- **R10** Los errores siguen yendo también al registro con su número de línea, como hasta ahora.
- **R11** El resto de la configuración se aplica siempre, con o sin errores (H4.1 R6): el título es solo informativo.

**Memoria**
- **R12** La lista de errores no se conserva tras ponerla en el título: solo queda el texto del título (unas decenas de bytes) y el `footprint` en reposo no cambia.

## Criterios de aceptación y verificación
| CA | Req. | Verificación | Estado |
|---|---|---|---|
| Los mensajes de valor dicen qué se acepta | R1 | Tests de `bamboo-config`: para cada clave con un valor inválido, el mensaje contiene la clave, el valor y el texto `values` de la tabla | Pasa (test de `bamboo-config` para las 12 combinaciones clave-valor) |
| Una clave mal escrita propone la correcta | R2 | Tests de `bamboo-config`: `font-sze`, `backgroud`, `cursor-colour` y `palete` proponen la clave; `xyz` no propone nada; una clave documentada pero no aplicada (`theme`) sigue sin aviso | Pasa (7 claves mal escritas proponen la correcta; 4 nombres lejanos no proponen nada; `theme` sigue sin aviso) |
| Una línea sin `=` orienta | R3 | Tests: `font-size: 14` menciona `=`; una palabra suelta no | Pasa |
| `+validate-config` valida el archivo | R4–R7 | Tests de `commands.rs` con cargador y lector inyectados: archivo válido (código 0, `valid`), con 1 y con varios errores (código 1, líneas `RUTA:LÍNEA: mensaje` en orden), sin archivo (0), `RUTA` que no existe (1), `$BAMBOO_CONFIG` inexistente (1), uso incorrecto (2) | Pasa (tests de `commands.rs` con lector inyectado y 6 pruebas con el binario real) |
| Un error no impide aplicar lo demás | R11 | Test de `Settings`: un archivo con un valor inválido y un color válido da el color | Pasa |
| El título refleja los errores | R8, R9 | Tests de la función pura que arma el título: sin errores, con uno, con varios; y que solo se cambia cuando difiere | Pasa (tests de `window_title`) |
| Aviso en la ventana real | R8, R9 | Manual: con Bamboo abierto, escribir `font-sze = 12`, guardar y ver el título; corregirlo y ver que vuelve a `Bamboo`; dejar dos errores y ver la cuenta; el resto del archivo se sigue aplicando | Pasa (probado por el usuario en su ventana real; el título se ve y se quita al corregir. Con el archivo borrado se conserva, como en R9) |
| Documentación | R1–R9 | `configuracion.md` (la sección de errores y `+validate-config`) | Pasa |
| Calidad | todos | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y CI en verde | Pasa |

## Decisiones que necesito que apruebes
1. **El aviso en la ventana es el título (R8).** Bamboo aún no tiene interfaz propia: ni barra de pestañas ni *overlay*. Las alternativas: un diálogo del sistema, que interrumpe en cada guardado con errores y exige AppKit directo; escribir el mensaje en la rejilla, que ensucia lo que muestra la shell; o dibujar una barra en el renderer, que es mucho trabajo para una interfaz que se rehará con las pestañas. El título se ve sin interrumpir, no cuesta una dependencia ni memoria, y se quita solo al corregir. Su límite: no se ve si la ventana tiene el título oculto, y cuando los programas puedan cambiar el título (`OSC 0` y `OSC 2`) habrá que decidir cuál manda; mientras haya errores, el de configuración. Si prefieres un diálogo o una barra, se cambia solo R8 y R9.
2. **`+validate-config` escribe los errores en la salida de errores y el resumen en la estándar (R5).** Así `bamboo +validate-config 2>/dev/null` da solo el veredicto, y el código de salida sirve en scripts y en la CI de quien versione su configuración.
3. **Las claves documentadas que Bamboo aún no aplica siguen sin avisar, también en `+validate-config`.** Es la decisión 3 de H4.1: copiar `docs/ejemplos/bamboo.conf` no debe llenar de ruido. El coste: `+validate-config` no avisa de que `theme` aún no hace nada. Se avisaría con una nota aparte que no cuente como error; lo dejo fuera por no añadir una segunda clase de avisos.
4. **La sugerencia usa la distancia de edición de Levenshtein, máximo 2 (R2).** Sin dependencia: son 15 líneas. Una sugerencia equivocada es peor que ninguna, así que el umbral es estricto (y menor que la mitad del nombre).
5. **Con un error en el título, el código de salida de `+validate-config` es 1 aunque Bamboo arranque (R6).** Es lo que espera un script. No hay una opción para tolerar avisos.
