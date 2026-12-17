# Pruebas

`scripts/check.sh` corre formato, clippy y todas las pruebas.

- Unitarias por crate.
- Compatibilidad: `tests/compat` compara el parser de Firu con `@usebruno/lang`.
- Integracion: la coleccion demo contra la API de prueba integrada (`firu demo`).
- UI: recorrido con Playwright y capturas.
