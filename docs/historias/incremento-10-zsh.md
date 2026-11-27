# Incremento 10 — Integración con zsh

**Demo**: con oh-my-zsh, powerlevel10k, autosuggestions y syntax-highlighting todo funciona; la barra lateral muestra directorio y código de salida; `cmd+shift+up` salta al prompt anterior.

**Depende de**: incrementos 8 y 9.

## Historias

### H10.1 Plugins y temas
Como usuario, quiero que mis plugins y mi tema de zsh funcionen igual que siempre.
- **CA**: probado con oh-my-zsh, zinit, powerlevel10k (incluido *instant prompt*), zsh-autosuggestions, zsh-syntax-highlighting, fzf-tab y modo vi.
- **CA**: sin parpadeos, desalineaciones ni secuencias visibles en pantalla.

### H10.2 Inyección automática
Como usuario, quiero que la integración sea automática sin tocar mi `.zshrc`.
- **CA**: la inyección usa `ZDOTDIR` y restaura el valor original.
- **CA**: los archivos del usuario se cargan una sola vez.
- **CA**: Bamboo no modifica ningún archivo del usuario.

### H10.3 Directorio heredado
Como usuario, quiero que las nuevas pestañas y ventanas abran en el directorio actual.
- **CA**: se usa OSC 7 con `working-directory = inherit`.

### H10.4 Estado en la barra lateral
Como usuario, quiero ver en la barra lateral el directorio, el comando en ejecución y si el último falló.
- **CA**: datos tomados de OSC 7 y OSC 133.
- **CA**: icono de error cuando el código de salida es distinto de 0.

### H10.5 Navegación por prompts
Como usuario, quiero saltar entre prompts y seleccionar la salida del último comando.
- **CA**: `jump_to_prompt:-1` y `jump_to_prompt:+1` usan las marcas OSC 133.
- **CA**: acción para seleccionar la salida del comando bajo el cursor.

### H10.6 Control de la integración
Como usuario, quiero poder desactivar la integración o cargarla manualmente.
- **CA**: `shell-integration = none` desactiva la inyección.
- **CA**: `source "$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh"` activa los hooks a mano.

## Control de memoria
- Los datos de integración (cwd, estado) son cadenas cortas por sesión; sin historial adicional.
