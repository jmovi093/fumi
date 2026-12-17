# Progreso

Entrada mas reciente arriba.

## 2026-12-17 — M2, M3 y M4 completos
- Hecho: `firu-core` (coleccion, variables, herencia, HTTP, QuickJS), CLI (`run`, `ls`, `check`, `new`,
  `serve`, `demo`), servidor con API, token, control de Host y vigilancia de archivos.
- Verificado: 22 pruebas; la coleccion demo da el mismo resultado en `firu` y en el CLI oficial `bru`
  (8 peticiones, 17 comprobaciones); `firu check` limpio en S12-Products.
- Siguiente: M5, interfaz.

## 2026-12-17 — M1 completo
- Hecho: `firu-lang` (bloques sin perdidas, diccionarios, modelo tipado, escritura minima).
- Verificado: 9 pruebas; `tests/compat` 8/8 contra el parser oficial, incluidas las 5 peticiones reales de S12-Products.
- Siguiente: M2, `firu-core` y CLI.

## 2026-12-17 — Arranque
- Hecho: investigacion del formato y la semantica, toolchain, documentos base (M0).
- Siguiente: M1, `firu-lang`.
