# Pruebas

`scripts/check.sh` corre formato, clippy y todas las pruebas.

- Unitarias por crate.
- Compatibilidad: `tests/compat` compara el parser de Fumi con `@usebruno/lang`.
- Integracion: la coleccion demo contra la API de prueba integrada (`fumi demo`).
- UI: recorrido con Playwright y capturas.

## Recorrido de la interfaz

Construir antes (`cd ui && npm run build`, luego `cargo build`) y correr:

```bash
PLAYWRIGHT_FROM=/ruta/a/package.json node scripts/e2e.mjs [carpeta-de-capturas]
```

`PLAYWRIGHT_FROM` apunta a un `package.json` cuyo `node_modules` tenga `playwright`.
Trabaja sobre una copia temporal de `examples/demo`.

## Peores casos

Probado con 500 peticiones, 6 niveles de carpetas, nombres y URL muy largos, texto no latino, un `.bru`
roto y una respuesta de 1,1 MB, en 1100 px y 390 px: sin desborde horizontal; carga en torno a 1,2 s.

## App instalada

Probar siempre el paquete instalado y abierto sin argumentos, no solo el binario compilado: asi se
encontro el cierre por la carpeta de documentos. En Linux, `xvfb` mas `xdotool`; en Windows,
`dockur/windows` (requiere KVM) manejado por su visor en el puerto 8006.
