# Diseño H7.5

Enlaces: [spec](spec.md), [H4.3](../H4.3-config-errors/spec.md), [H7.2](../H7.2-keybind-config/diseno.md), [H7.3](../H7.3-key-sequences/diseno.md), [atajos.md](../../atajos.md), [configuracion.md](../../configuracion.md).

## Dónde se engancha
```
bamboo-input  ACTIONS: (nombre, Action, descripción)                         R1
            actions() -> [(nombre, descripción)]                          R2
            Keybinds::entries() -> Vec<(Vec<Trigger>, &Action)>            R3, R6
bamboo-app    settings::keybinds_of(&Config) -> Keybinds                     R5 (lo usan Settings y el comando)
            commands: +list-actions, +list-keybinds [--default]            R4 a R9
```

## `bamboo-input`
- **Descripciones.** `ACTIONS` pasa a `&[(&str, Action, &str)]`. `actions()` añade al final `send_text:<text>` y `unbind` con las suyas. Las marcas de R2 se escriben en el propio texto de la descripción (no se calculan), y un test comprueba que `search` y `open_config` llevan «(not available yet)» y que las acciones de `main_screen_only` llevan «(main screen only)».
- **`entries()`.** Recorre el trie en profundidad acumulando los pasos y recoge `(pasos, &Action)`. Después ordena por `(rango de la acción, texto del atajo)`: el rango es la posición en `ACTIONS`, y los `SendText` van después ordenados por sus bytes. El texto del atajo es `Steps(pasos).to_string()`. Se ordena en `bamboo-input` porque ahí están `ACTIONS` y `Steps`; el comando solo formatea.

## `bamboo-app`
- **La tabla.** `Settings::from_config` construye hoy la tabla en línea; se saca a `keybinds_of(config: &Config) -> Keybinds` y lo usan los dos.
- **Columnas.** La anchura es la del atajo (o nombre) más largo más dos espacios. Una función `columns(rows) -> String` sirve a los dos comandos.
- **Salida.** `out.write_all` con el texto entero, tratando `BrokenPipe` como éxito, igual que `+show-config` (`bamboo +list-keybinds | head`).
- `Sources` no cambia: `+list-keybinds` usa `load`, y `+list-actions` no lee nada.

## Alternativas descartadas
- **Ordenar por tecla**: ver la decisión 2 de la spec.
- **Calcular las marcas «(not available yet)»** a partir de un conjunto de acciones sin implementar: es otra lista que mantener; el texto de la descripción basta y el test la vigila.
- **Imprimir `keybind = …`**: ver la decisión 3.
