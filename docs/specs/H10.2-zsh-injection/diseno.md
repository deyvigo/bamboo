# Diseño H10.2

Enlaces: [spec](spec.md), [H1.1](../H1.1-pty-shell/spec.md) (lanzar la shell), [H9.6](../H9.6-remember-size/spec.md) (carpeta XDG y escritura atómica), [integracion-zsh.md](../../integracion-zsh.md), [arquitectura.md](../../arquitectura.md).

## Dónde se engancha
```
shell-integration/zsh/   .zshenv, bamboo.zsh                                  R1, R5–R11
bamboo-shell             ZSHENV, BAMBOO_ZSH (include_str!)                    R1
                         resources_dir_with(env) -> Option<PathBuf>            R2
                         install(dir) -> io::Result<PathBuf>                  R2
                         zsh_env(zdotdir, dir) -> Injection (H10.6: sin program) R3, R4
                         tests con el zsh real                                R5–R12
bamboo-pty               SpawnOptions::env_remove: Vec<OsString>              R4
bamboo-app               session.rs: install + zsh_env antes de Pty::spawn     R2–R4
```

`bamboo-shell` no depende de nada más (ni de `bamboo-pty`): devuelve las variables a poner y a quitar, y `bamboo-app` las pasa a `SpawnOptions`. Así sus tests no necesitan un PTY.

## Carpeta e instalación (R2)
- `resources_dir_with(&dyn Fn(&str) -> Option<String>)`, como `state_path_with` de H9.6: `XDG_DATA_HOME` no vacía → `<ella>/bamboo`; si no, `HOME` → `~/.local/share/bamboo`. La integración queda en `<dir>/shell-integration/zsh/`, la misma forma que tendrá `Resources` en H12 y que H10.6 expondrá como `BAMBOO_RESOURCES`.
- `install(dir)`: `create_dir_all`; por cada archivo, si `fs::read` devuelve lo mismo, nada; si no, se escribe en `<nombre>.tmp-<pid>` y se hace `rename`. Dos Bamboo a la vez escriben lo mismo, así que el último `rename` gana sin dejar un archivo a medias.
- Se llama en cada `Session::spawn` con zsh: leer dos archivos pequeños cuesta menos que lanzar zsh, y así un archivo borrado mientras Bamboo está abierto vuelve en la siguiente pestaña.

## Variables (R3, R4)
```rust
pub struct Injection {
    pub set: Vec<(OsString, OsString)>,   // ZDOTDIR, y BAMBOO_ZSH_ZDOTDIR si había
    pub remove: Vec<OsString>,            // BAMBOO_ZSH_ZDOTDIR si no había
}
pub fn is_zsh(program: &Path) -> bool;
pub fn zsh_env(program: &Path, zdotdir: Option<OsString>, dir: &Path) -> Option<Injection>;
```
`None` si el programa no es zsh. `SpawnOptions` gana `env_remove`, que `Pty::spawn` aplica con `Command::env_remove` antes de las variables de `env`.

## Los scripts (R5–R11)

### `.zshenv`
```zsh
# Bamboo's zsh integration. Puts ZDOTDIR back and loads the user's files as zsh would.
if [[ -n "${BAMBOO_ZSH_ZDOTDIR+X}" ]]; then
    'builtin' 'export' ZDOTDIR="$BAMBOO_ZSH_ZDOTDIR"
    'builtin' 'unset' 'BAMBOO_ZSH_ZDOTDIR'
else
    'builtin' 'unset' 'ZDOTDIR'
fi

# At the top level, not in a function, so what the user's file defines stays global.
'builtin' 'typeset' _bamboo_file="${ZDOTDIR-$HOME}/.zshenv"
[[ ! -r "$_bamboo_file" ]] || 'builtin' 'source' '--' "$_bamboo_file"
if [[ -o 'interactive' ]]; then
    _bamboo_file="${${(%):-%x}:A:h}/bamboo.zsh"
    [[ ! -r "$_bamboo_file" ]] || 'builtin' 'source' '--' "$_bamboo_file"
fi
'builtin' 'unset' '_bamboo_file'
```
- Las órdenes van entre comillas (`'builtin'`): las comillas impiden expandir alias, y `builtin` salta las funciones con el mismo nombre (R9).
- `${ZDOTDIR-$HOME}` y no `:-`: zsh usa `$HOME` solo si `ZDOTDIR` no está definida; si está vacía, busca `/.zshenv` (comprobado con zsh 5.9), que es lo que da `${ZDOTDIR-$HOME}/.zshenv`. Un test lo fija contra zsh sin Bamboo.
- La ruta de `bamboo.zsh` sale de `%x` (el archivo que se está ejecutando), resuelta con `:A`, porque `ZDOTDIR` ya no apunta aquí.
- Sin `always` (decisión 7 de la spec): un error del `.zshenv` del usuario que corta el arranque corta también el resto de este archivo, como zsh se salta `.zprofile`, `.zshrc` y `.zlogin`. Un `return` del usuario solo sale de su archivo, así que `bamboo.zsh` se carga. `_bamboo_file` existe solo durante el arranque; si el usuario tuviera una variable con ese nombre, se perdería, de ahí el prefijo.
- zsh lee después `$ZDOTDIR/.zprofile`, `.zshrc` y `.zlogin` evaluando `ZDOTDIR` en cada paso, así que el `.zshenv` de Bamboo no tiene que cargarlos (R6). Los de `/etc` (`/etc/zprofile` con `path_helper`, `/etc/zshrc`) se cargan como siempre, porque no dependen de `ZDOTDIR`.

### `bamboo.zsh`
```zsh
# Bamboo's zsh integration: the hooks. Loaded once per shell.
[[ -z "${BAMBOO_SHELL_INTEGRATION-}" ]] || 'builtin' 'return' 0
'builtin' 'typeset' -g BAMBOO_SHELL_INTEGRATION=1
```
H10.3–H10.5 añaden aquí sus funciones en `precmd_functions` y `preexec_functions`.

### Shells hijas (R11)
Como el `.zshenv` restaura `ZDOTDIR` y borra `BAMBOO_ZSH_ZDOTDIR` antes de nada, el entorno exportado ya es el original; una zsh hija lo hereda tal cual. `BAMBOO_SHELL_INTEGRATION` no se exporta.

## Tests con zsh (`bamboo-shell/tests/zsh.rs`)
- Un `HOME` temporal con `.zshenv`, `.zprofile`, `.zshrc` y `.zlogin` que hacen `print -r -- <nombre> >> $LOG`, y una carpeta `zdot/` con los mismos que escriben `zdot/<nombre>`.
- `run(injected, args, env)`: `Command::new("/bin/zsh")` con `env_clear()`, `HOME`, `LOG`, `PATH` mínimo y, si `injected`, las variables de `zsh_env` con una carpeta instalada en el temporal. La orden final (`-c`) imprime `ZDOTDIR`, `BAMBOO_ZSH_ZDOTDIR` (con `${+…}` para distinguir sin definir) y `BAMBOO_SHELL_INTEGRATION`. Cada caso compara el registro y la salida con y sin inyección.
- `/etc/zshenv` no se puede cambiar: el caso de R9 con alias y funciones se prueba con `zsh -f`, que no lee nada, cargando a mano un archivo que define `alias source=false` y `unset() { false }` y después el `.zshenv` de Bamboo con `ZDOTDIR` apuntando a su carpeta.
- Un `.zshenv` del usuario que acaba con `return 1` (se carga `bamboo.zsh`) y otro con `${nope?broken}` (todo igual que sin Bamboo: solo se carga `.zshenv` y zsh sale con 1).
- Los casos interactivos usan `zsh -i -c`, que carga `.zshrc` sin necesitar un terminal (zsh avisa si no hay TTY en `stderr`; se ignora `stderr` salvo en el test de «no escribe nada», que compara con el `stderr` sin Bamboo).
- Si `/bin/zsh` no existe, cada test vuelve al principio con un `eprintln!`.

## Alternativas descartadas
- **Pasar `-c 'source …'` o un `--rcs` propio a zsh**: cambia cómo arranca la shell (deja de ser de login o interactiva) y se ve en `ps`.
- **Cargar los archivos del usuario desde el `.zshrc` de Bamboo** (en lugar de restaurar `ZDOTDIR` en el `.zshenv`): obliga a imitar el orden de zsh para `.zprofile` y `.zlogin`, y `$ZDOTDIR` valdría la carpeta de Bamboo mientras se cargan, lo que rompe a quien lo usa (p10k, `HISTFILE`, los entornos de `scripts/zsh-plugins.sh`).
- **Escribir una línea en el `.zshrc` del usuario**: lo prohíbe la historia.
- **Cargar `bamboo.zsh` en un bloque `always`** (como Ghostty): con un error en el `.zshenv` del usuario, zsh continúa con `.zprofile`, `.zshrc` y `.zlogin`, que sin Bamboo se salta (decisión 7).
- **Registrar los hooks en un `precmd` de una sola vez desde esta historia**: sin hooks que registrar sería código sin uso; llega con H10.3.
