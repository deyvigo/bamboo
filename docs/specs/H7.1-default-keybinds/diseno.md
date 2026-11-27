# Diseño H7.1

Enlaces: [spec](spec.md), [arquitectura.md](../../arquitectura.md), [memoria.md](../../memoria.md), [atajos.md](../../atajos.md), [H1.1](../H1.1-pty-shell/diseno.md), [H6.1](../H6.1-scrolling/diseno.md), [H6.2](../H6.2-selection-clipboard/spec.md).

## Dónde se engancha
```
bamboo-input  Action { Copy, Paste, Scroll*, *FontSize, ClearScreen, Search, ReloadConfig, OpenConfig, SendText(Box<[u8]>) }
            Trigger { key: BindKey, mods: BindMods }
            Keybinds { map: HashMap<Trigger, Action> }
              ├─ defaults(Platform)        la tabla de R5, con cmd → ctrl+shift en Linux (R6)
              ├─ with_user(base, user)     la capa del usuario encima (R3); el parser es de H7.2
              └─ get(&Trigger)             sin asignar memoria (R17)
bamboo-app    app.rs: handle_key → extend (con selección) → Keybinds::get → encode      (R4, R14)
            apply_action(Action)         copy/paste/scroll/send_text/fuente/clear/reload (R9 a R13)
            Settings + font_size_pt actual (override de sesión)                           (R10)
bamboo-term   Terminal::clear_history() pasa a ser pub (R11)
```

## `bamboo-input`
- **Tipos.** `BindKey` es un enum (`Char(char)`, `Enter`, `Tab`, `Backspace`, `Escape`, flechas, `Home`, `End`, `Insert`, `Delete`, `PageUp`, `PageDown`, `Function(u8)`, `Space`) con `From<Key>` solo para las teclas que pueden ser atajos (las del teclado numérico no). `BindMods` son cuatro booleanos (`shift`, `alt`, `ctrl`, `cmd`); `Modifiers` ya existe, pero lleva `meta` (estado de `macos-option-as-alt`), que no es parte de la combinación: `BindMods::from(Modifiers)` lo descarta. `Trigger` deriva `Hash` y `Eq`.
- **La tabla.** Un `HashMap<Trigger, Action>` de unas 35 entradas. `SendText` guarda `Box<[u8]>` (no `Vec`, sin capacidad sobrante). Con ese tamaño un `HashMap` de `std` cuesta bien por debajo de 4 KiB y no hace falta un trie (el trie de H7.3 es para secuencias y se añade entonces). La tabla es inmutable tras construirla; la aplicación guarda un `Arc<Keybinds>` y una recarga (H7.2) lo sustituye entero.
- **Por defecto, una vez.** `defaults(platform)` escribe las filas con `cmd` y, para Linux, las pasa por `cmd_as_ctrl_shift` antes de insertarlas. Un `debug_assert!` y un test comprueban que no hay dos filas con el mismo `Trigger` tras la sustitución (R6). `Platform` es un enum (`MacOs`, `Linux`) en lugar de `cfg!`, para probar las dos en un mismo sistema; la aplicación pasa `Platform::current()`.
- **Pantalla alternativa (R8).** `get` no sabe de pantallas. `Action::main_screen_only()` dice qué acciones (`Scroll*`) no valen en la alternativa; el llamador, con la pantalla alternativa activa, trata esas acciones como «sin atajo» y deja pasar la tecla. Así la regla está junto a la acción y no repartida por la aplicación.
- **`encode` (R15).** Se eliminan `backspace(mods)` con `logo`/`ctrl` y los casos `cmd` y `alt` de `arrow`. `Backspace` envía `0x7f`, o `ESC 0x7f` con `alt` (`ctrl` y `shift` no cambian); las flechas con `cmd` no envían nada (la excepción que dejaba pasar `Backspace`, `←` y `→` con `cmd` desaparece: `cmd` + cualquier tecla es reservado) y con `alt` usan la secuencia xterm de siempre. Los tests de esas teclas pasan a ser tests de `defaults`.
- **Sin dependencias nuevas** y sin winit: el tipo servirá igual a H7.2 (parser) y H7.5 (listado).

## `bamboo-app`
- **`handle_key`.** Se sustituyen `clipboard_key` y `scroll_key` por una sola consulta. La tecla se construye en `translate_trigger(event, mods)`: en macOS usa `KeyEventExtModifierSupplement::key_without_modifiers()` (la tecla sin `shift` ni `option`, que es lo que hace estable `cmd+shift+,`); en el resto, `logical_key` en minúscula. Las teclas con texto se reducen a su primer `char`. Si no hay atajo, el flujo sigue como hoy: `translate_key` → `encode`.
- **`apply_action`.** Un `match` sobre `Action` en `app.rs`. Cada rama reutiliza lo que ya hay: `clipboard::copy_selection`, `paste_clipboard`, `pointer::apply_scroll` (con `rows − 1` para la página, que `scroll_key` calculaba) y `write_to_shell` precedida de `show_what_is_typed`. `Search` y `OpenConfig` hacen `tracing::debug!` y devuelven.
- **Tamaño de fuente.** `Gui` guarda `font_size_pt: f32` (el vigente) además de `Settings`. `increase`/`decrease` lo cambian ±1 pt con `clamp(6, 72)` y llaman al mismo camino que una recarga con `changes.font_size` (`renderer.set_font_size`, reajuste de rejilla y un solo `resize` del PTY). `reset_font_size` lo fija a `settings.font_size_pt`. En `reload_config`, el nuevo `font_size_pt` solo sustituye al vigente si `changes.font_size` es cierto.
- **`clear_screen`.** En la pantalla principal: `Terminal::clear_history()` (hoy privado; pasa a `pub`, ya pone `display_offset` a 0 y daña la pantalla) y `write_to_shell(b"\x0c")`. En la alternativa, nada.
- **`reload_config`.** Llama a `Gui::reload_config`, el mismo método que `SIGUSR2`.

## Alternativas descartadas
- **Un `match` sobre `(Key, Modifiers)` en vez de una tabla:** es lo que hay y no puede redefinirse; la tabla es lo que H7.2 necesita.
- **Atajos por tecla física (`KeyCode`):** son estables entre idiomas, pero `cmd+plus` o `cmd+,` dejan de significar lo que dice el archivo en un teclado que no es el US. Se usa la tecla lógica sin modificadores.
- **Dejar las convenciones de macOS en `encode` como respaldo:** `unbind` no podría desactivarlas.
- **`clear_screen` escribiendo `CSI H CSI 2 J` en la rejilla desde la aplicación:** deja el prompt del shell donde estaba y desincroniza lo que el shell cree que hay en pantalla.
