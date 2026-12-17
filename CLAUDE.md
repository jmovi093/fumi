# Firu — guia de trabajo para agentes

Firu es un cliente de API en Rust compatible con colecciones de Bruno (`.bru`).
Objetivo doble de Josue: aprender Rust y tener una pieza de portafolio.

## Antes de tocar nada
1. Leer `PROGRESS.md` (estado real y siguiente paso) y `ROADMAP.md`.
2. `source scripts/env.sh`.

## Ciclo de trabajo
1. Tomar la siguiente tarea sin marcar del hito actual en `ROADMAP.md`.
2. Implementar con pruebas. Verificar de verdad (`scripts/check.sh`, y la UI en navegador).
3. Marcar la tarea, anotar en `PROGRESS.md` (que se hizo, como se verifico, que falta).
4. Decision no obvia: una entrada en `docs/DECISIONS.md`.
5. Concepto de Rust nuevo que valga la pena: nota en `docs/learning/`.
6. Commit pequeno por tarea.

## Reglas
- Sin emojis en ningun lado. Iconos: `lucide-react` o SVG propio.
- UI: seguir `docs/DESIGN.md` (sale de las skills `emil-design-eng` y `apple-design`; releerlas para cambios grandes).
- Nunca perder datos del usuario: guardar un `.bru` no puede borrar bloques que Firu no entiende.
- Las colecciones reales de Josue (`~/htdocs-proyectos/bruno`) son solo lectura y no se copian al repo.
- `firu-lang` no depende de red ni de async; `firu-core` no depende de HTTP-servidor ni UI.
- Los comentarios explican el porque. Josue esta aprendiendo: preferir Rust claro antes que ingenioso.
- El servidor ejecuta peticiones y scripts: nunca exponerlo a internet (ver `docs/SECURITY.md`).

## Mapa
| Ruta | Que es |
|---|---|
| `crates/firu-lang` | Parser y escritor `.bru`, sin perdidas |
| `crates/firu-core` | Coleccion, variables, HTTP, scripts, aserciones |
| `crates/firu-server` | API local + UI embebida |
| `crates/firu-cli` | Binario `firu` |
| `ui/` | React + Vite |
| `desktop/` | Envoltorio Tauri |
| `examples/demo` | Coleccion de demostracion |
| `tests/compat` | Comparacion contra el parser oficial de Bruno |
