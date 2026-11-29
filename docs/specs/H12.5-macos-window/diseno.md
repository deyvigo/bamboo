# Diseño H12.5

Enlaces: [spec](spec.md), [H0.2](../H0.2-native-window/diseno.md), [H9.4](../H9.4-workspace-management/spec.md) (cerrar un espacio), [H11.3](../H11.3-restore-state/spec.md).

## Dónde se engancha
```
bamboo-config  quit-after-last-window-closed: bool, false                                   R9
bamboo-app     reopen.rs (nuevo): manejador de kAEReopenApplication con objc2 que manda       R5–R7
                   UserEvent::Reopen por el proxy
               app.rs: App::close_window (guarda, borra la sesión, suelta la Gui; termina    R1–R4, R8, R9
                   si la clave lo dice); CloseRequested pregunta (should_close_all);
                   tabs vacías y ShellExited sin Gui ya no terminan; Reopen crea la Gui
                   (releyendo la configuración) o trae la ventana al frente
```

## Cerrar
- `App::close_window(event_loop)`: `gui.save_window_state()` (lo de H9.6/H9.9) y `session_state::remove()`; `self.gui = None`; si `quit_after_last_window_closed` (de la `Gui` antes de soltarla), `event_loop.exit()`.
- `exiting`: con `Gui`, `save_state` como hoy; sin ella, nada.
- `ShellExited` sin `Gui` se ignora (llega de sesiones que ya se soltaron).

## Reabrir
- El manejador se instala en el primer `resumed` (ya existe `NSApp`) y guarda el proxy en un `OnceLock`.
- `UserEvent::Reopen`: sin `Gui`, `read_config` → `Settings` → `Gui::new` (avisos de configuración incluidos); con `Gui`, `set_minimized(false)` y `focus_window`.
