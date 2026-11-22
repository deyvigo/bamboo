# Specs (SDD ligero)

uTrr se desarrolla con **desarrollo guiado por especificación**: la spec se escribe y se revisa antes del código, y cada criterio de aceptación (CA) se enlaza a una verificación concreta.

## Flujo

```
historia → spec → diseño → tareas → implementación → verificación
```

| Paso | Archivo | Contenido |
|---|---|---|
| Historia | [historias/](../historias/) | El *qué* de alto nivel y sus CA. |
| Spec | `spec.md` | Alcance, fuera de alcance, requisitos numerados (`R1…`) y tabla **CA → verificación**. |
| Diseño | `diseno.md` | Decisiones técnicas y alternativas descartadas. Enlaza a [arquitectura.md](../arquitectura.md) y [memoria.md](../memoria.md). |
| Tareas | `tareas.md` | Checklist ordenada; cada tarea cita los `R*` que cubre. |

## Reglas

- Una carpeta por historia: `docs/specs/H<inc>.<n>-<slug>/`.
- Si la implementación obliga a cambiar un requisito, se actualiza primero la spec.
- Una historia está terminada cuando todas las filas de verificación de su spec pasan. Esto se suma a la "Definición de terminado" de [roadmap.md](../roadmap.md).

## Specs

| Historia | Carpeta |
|---|---|
| H0.1 Workspace y CI | [H0.1-workspace-ci](H0.1-workspace-ci/spec.md) |
