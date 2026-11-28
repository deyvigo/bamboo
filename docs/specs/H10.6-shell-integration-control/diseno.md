# Diseño H10.6

Enlaces: [spec](spec.md), [H10.2](../H10.2-zsh-injection/diseno.md) (inyección), [H10.3](../H10.3-inherit-directory/diseno.md) (clave `working-directory`, `OSC 7`), [H10.5](../H10.5-prompt-navigation/diseno.md) (`OSC 133`), [H4.3](../H4.3-config-errors/spec.md) (errores de configuración), [integracion-zsh.md](../../integracion-zsh.md).

## Dónde se engancha
```
bamboo-config   config.rs: enum ShellIntegration { Auto, Zsh, None }               R1
                keys.rs: Key "shell-integration"; fuera de PENDING                 R1
bamboo-shell    RESOURCES: &str = "BAMBOO_RESOURCES"                               R5
                zsh_env(zdotdir, dir) -> Injection (sin mirar el programa)         R2–R4
                tests con el zsh real: carga manual                                R6–R8
bamboo-app      settings.rs: shell_integration                                     R1
                session.rs: environment(program, mode, zdotdir, resources)         R2–R5
```

## Configuración (R1)
```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShellIntegration {
    /// Injected when the shell is zsh by name.
    #[default]
    Auto,
    /// Injected whatever the name of the shell.
    Zsh,
    /// Never injected; `bamboo.zsh` can still be loaded by hand.
    None,
}
```
La clave sigue el patrón de `working-directory`: `Reload::Live`, `values: "auto, zsh or none"`, plantilla `shell-integration = auto`. `Settings` la copia; como se lee al abrir cada sesión, un cambio no necesita acción.

## Entorno de una sesión (R2–R5)
Hoy `inject` mezcla la decisión con el disco y el entorno real. Se parte en dos:

```rust
/// What is added to the environment of a shell: the injection, if any, and
/// BAMBOO_RESOURCES. `resources` is the folder with the integration installed, `None`
/// when it could not be.
fn environment(
    program: &Path,
    mode: ShellIntegration,
    zdotdir: Option<OsString>,
    resources: Option<&Path>,
) -> Injection
```
- Sin `resources`: vacío (ni variable ni inyección; el `warn` ya lo dio quien instaló).
- Con `resources`: siempre `BAMBOO_RESOURCES=<resources>`; y además `zsh_env(zdotdir, resources/shell-integration/zsh)` si `mode` es `Zsh`, o `Auto` con `is_zsh(program)`.
- `inject(options, mode)` resuelve `resources_dir()`, llama a `install` (siempre, decisión 3), lee `ZDOTDIR` y aplica lo que devuelve `environment`. Los tests cubren `environment` sin tocar el disco ni el entorno.

`zsh_env` deja de comprobar el programa y devuelve `Injection` sin `Option`: la decisión vive en un único sitio. Sus tests de «solo zsh» pasan a ser de `environment`; `is_zsh` sigue en `bamboo-shell` con sus casos.

`BAMBOO_RESOURCES` no entra en `zsh_env`: así el test de H10.2 que compara el entorno exportado con y sin inyección sigue comparando lo mismo, y la variable llega también sin inyección.

## Carga manual (R6–R8)
`bamboo.zsh` no cambia: ya sale si `BAMBOO_SHELL_INTEGRATION` está definida (H10.2 R10), registra `_bamboo_precmd` y `_bamboo_preexec` al cargar y `_bamboo_report_pwd` en `chpwd` solo desde el primer `precmd` (H10.3), así que cargado desde el `.zshrc` no emite nada durante el arranque.

Con la inyección, `bamboo.zsh` se carga desde el `.zshenv` de Bamboo, antes del `.zshrc` del usuario; la línea manual llega después y sale en la primera línea.

Tests nuevos en `bamboo-shell/tests/zsh.rs`:
- `Sandbox::run_with_input` gana `BAMBOO_RESOURCES` (la carpeta instalada) en ambos casos, para que la línea manual tenga a dónde apuntar sin inyección. No cambia lo que comparan los tests de H10.2, porque está en las dos ejecuciones.
- `.zshrc` con la línea manual y `cd /` después; sin inyección y con `-i` y entrada: `INTEGRATION=1`, `OSC 7` y `OSC 133;A` en cada prompt (mismo número que con inyección y sin la línea), nada de `OSC 7` antes del primer prompt.
- Con inyección y la línea: hooks una vez (`$precmd_functions`) y la misma salida que con inyección sin la línea.
- Zsh hija con la línea en el `.zshrc`: `INTEGRATION=1` y los hooks.

## Alternativas descartadas
- **`BAMBOO_RESOURCES` apuntando a `shell-integration/zsh`**: más corto de escribir, pero no es la ruta que pide el CA ni la forma de `Resources` en H12.
- **Instalar los archivos solo cuando se inyecta**: con `none` la línea manual apuntaría a una carpeta que puede no existir (primera vez, o borrada).
- **Avisar cuando `shell-integration = zsh` y el ejecutable no se llama `zsh`**: es justo el caso para el que existe el valor.
- **Una opción en `bamboo.zsh` para no emitir nada si no está dentro de Bamboo** (`TERM_PROGRAM`): el usuario ya decide con la línea protegida (decisión 4), y una zsh dentro de `tmux` dentro de Bamboo no siempre conserva `TERM_PROGRAM`.
