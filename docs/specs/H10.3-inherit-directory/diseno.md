# Diseño H10.3

Enlaces: [spec](spec.md), [H10.2](../H10.2-zsh-injection/spec.md) (inyección), [H10.1](../H10.1-zsh-plugins/diseno.md) (registro de lo no soportado), [H8.4](../H8.4-tab-titles/spec.md) (directorio desde el sistema), [H4.3](../H4.3-config-errors/spec.md) (errores de configuración), [integracion-zsh.md](../../integracion-zsh.md).

## Dónde se engancha
```
shell-integration/zsh/bamboo.zsh   _bamboo_report_pwd en precmd y chpwd            R1, R2
bamboo-term     osc_dispatch: OSC 7 -> CurrentDirectory { host, path }            R3
                Terminal::current_directory() -> Option<&CurrentDirectory>
bamboo-config   working-directory: WorkingDirectory { Inherit, Home, Path(PathBuf) } R5
bamboo-pty      SpawnOptions::cwd: Option<PathBuf> -> Command::current_dir         R6
                Pty::cwd() (el directorio de la shell según el sistema)           R7
                hostname() con rustix::system::uname                             R4
bamboo-app      directory.rs (sin winit): elegir el directorio                    R4, R6–R9
                Session::spawn(.., cwd); new_tab hereda, new_window y la primera no
```

## `bamboo.zsh`
```zsh
_bamboo_report_pwd() {
    'builtin' 'emulate' -L zsh -o extended_glob
    # Bytes, not characters, so UTF-8 is encoded byte by byte.
    'builtin' 'local' LC_ALL=C
    'builtin' 'printf' '\e]7;file://%s%s\e\\' "$HOST" \
        "${PWD//(#m)[^A-Za-z0-9\/._~-]/%${(l:2::0:)$(( [##16] #MATCH ))}}"
}

_bamboo_precmd() {
    _bamboo_report_pwd
    (( ${chpwd_functions[(Ie)_bamboo_report_pwd]} )) || chpwd_functions+=(_bamboo_report_pwd)
}

(( ${precmd_functions[(Ie)_bamboo_precmd]} )) || precmd_functions+=(_bamboo_precmd)
```
- **`chpwd` se registra en el primer `precmd`**, no al cargar: un `cd` en el `.zshrc` del usuario emitiría `OSC 7` durante el arranque, y el *instant prompt* de p10k avisa de cualquier salida entonces. Un test lo fija con un `.zshrc` que hace `cd /`.
- **Asignaciones a `precmd_functions` y `chpwd_functions` en lugar de `add-zsh-hook`**: no dejan en la shell del usuario una función autocargada que no tenía, y un alias o una función no las afectan. La comprobación `(Ie)` evita añadir una función dos veces.
- Con `LC_ALL=C`, `#MATCH` da el valor de cada byte, también los de UTF-8 (comprobado con zsh 5.9: `a b;c%d/ñandú` → `a%20b%3Bc%25d/%C3%B1and%C3%BA`); lo fija un test.
- Termina en `ST` (`ESC \`), que todos los parsers aceptan.
- Los tests ejecutan `zsh -i` con las órdenes por la entrada estándar: así zsh corre `precmd` antes de cada una, como en un prompt.

## `bamboo-term`
- `pub struct CurrentDirectory { pub host: String, pub path: PathBuf }` y `current_directory: Option<CurrentDirectory>` en `Terminal`.
- vte parte los parámetros por `;`: la URL es `params[1..]` unida con `;`. `parse_file_url(&[u8]) -> Option<CurrentDirectory>`: quita `file://`, separa el host hasta la primera `/`, decodifica los `%XX` de la ruta a bytes (`OsStr::from_bytes`), exige que empiece por `/` y que no pase de 4096 bytes.
- `reset()` (`ESC c`) no toca `current_directory`.
- El test de registro de H10.1 que esperaba `OSC 7` pasa a usar otro número (`OSC 8`).

## `bamboo-config`
- `WorkingDirectory` en `config.rs`, por defecto `Inherit`. `apply`: `inherit`, `home`, `~` o `~/…` (se guarda tal cual y se expande al usarse, como `~` en `config-file`), o una ruta que empieza por `/`. `show` devuelve el texto original.
- Se quita `working-directory` de `PENDING`; la plantilla (`+show-config --default`) y `docs/ejemplos/bamboo.conf` ya la tienen.

## `bamboo-pty`
- `SpawnOptions::cwd: Option<PathBuf>`: si es `Some`, `Command::current_dir`. Si la carpeta no vale, `spawn` fallaría, así que la aplicación la comprueba antes (R9).
- `Pty::cwd()` → `process_cwd(self.pid())` (la shell, no el programa en primer plano: con `vim` abierto en otra carpeta se hereda la de la shell).

## `bamboo-app/src/directory.rs`
```rust
pub struct Source<'a> {
    pub osc: Option<&'a CurrentDirectory>,  // del terminal activo
    pub system: Option<&'a Path>,            // Pty::cwd() de la shell activa
}
pub struct Env<'a> { pub home: Option<&'a Path>, pub own: Option<&'a Path>, pub hostname: &'a str }

/// Where a new shell starts; `None` leaves it where Bamboo is.
pub fn choose(setting: &WorkingDirectory, source: Option<Source>, env: &Env,
              is_dir: &dyn Fn(&Path) -> bool) -> Option<PathBuf>;
pub fn is_local(host: &str, hostname: &str) -> bool;
```
- `source` es `None` en la primera sesión y en `new_window` (R8): `own` si no es `/`, si no `home`.
- `is_dir` entra como función para probar R9 sin tocar el disco.
- `Places { home, own, hostname }` se lee una vez al arrancar (decisión 4) y se guarda en la ventana. `spawn_session(inherit: bool)`: para `new_tab` arma `Source` con el terminal (bloqueado solo para copiar el directorio) y `Pty::cwd()` de la sesión activa, y pasa el resultado a `Session::spawn`.

## Alternativas descartadas
- **Solo el directorio del sistema, sin `OSC 7`**: cumple con lo local, pero la historia pide `OSC 7`, y H10.4 lo necesita igualmente para la barra lateral.
- **El directorio del programa en primer plano** (`Pty::foreground`): con `vim` o `less` en otra carpeta se abriría allí, no donde está la shell.
- **Emitir solo en `chpwd`**: el primer prompt no lo diría hasta el primer `cd`; habría que emitir también al cargar, que es salida durante el arranque (el *instant prompt* de p10k avisa).
- **`add-zsh-hook`**: deja la función `add-zsh-hook` cargada en la shell del usuario, y sus órdenes internas sí se ven afectadas por funciones con el mismo nombre.
- **`kitty-shell-cwd://`**, que no necesita codificar la ruta: no es estándar y Bamboo tendría que entender dos formas.
