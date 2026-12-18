# Progreso

Entrada mas reciente arriba.

## 2026-12-18 — M8, cierre del MVP
- Hecho: ventana sin marco; generar codigo; historial de respuestas con comparacion; iteraciones con datos JSON; `fumi mcp`.
- Verificado: `scripts/check.sh` limpio; prueba en navegador (codigo, historial, editor de datos, ejecucion de 3 iteraciones: 69/69); MCP probado por stdin con las 10 herramientas y rechazo de rutas fuera de la carpeta; ventana sin marco probada en Xvfb (cerrar funciona).
- Sin verificar: minimizar/maximizar/arrastrar (sin gestor de ventanas en la pantalla virtual); instalador de Windows con esta version.
- Siguiente: regenerar instaladores; proxy, certificados de cliente y panel de cookies; importar Postman/cURL en bloque; mas tipos de auth.

## 2026-12-17 — CI activo
- Verificado: pruebas en verde en GitHub y trabajo `windows` (MSVC, 22 min) con artefacto `fumi-windows`.
- Sin probar: ese instalador MSVC no se ha ejecutado; el probado en la VM es el compilado desde Linux.
- Siguiente: medir en Windows contra Bruno; actualizar las acciones que usan Node 20.

## 2026-12-17 — Probado instalado en Linux y en Windows 11
- Hecho: `.deb` instalado y usado con xdotool; Windows 11 Enterprise de evaluacion en `dockur/windows`
  (disco en `/mnt/data/dev/winvm`, contenedor `fumi-windows`, puertos 8006 y 3389 solo en localhost).
- Corregido: cierre al abrir sin carpeta de documentos; descargas sin aviso; colecciones creadas por
  fuera que no aparecian; ventana mas grande que la pantalla; detalles visuales.
- Verificado en Windows: instalador, `fumi.exe` 17 de 17, ejecutar todo, descargar, copiar, recarga en vivo.
- Siguiente: activar CI; medir en Windows contra Bruno.

## 2026-12-17 — Comparacion con Bruno y preparacion de Windows
- Hecho: mediciones en `docs/bench`; cliente HTTP reutilizado; arbol con memo.
- Verificado: `scripts/check.sh`, e2e completo.
- Siguiente: VT-x activado en el BIOS y reinicio; montar Windows en Docker (dockur/windows) y probar
  el instalador `Fumi_0.1.0_x64-setup.exe` (en `~/compartir`). Puertos solo en localhost o tailnet.

## 2026-12-17 — M7 casi completo
- Hecho: `fumi.exe` e instalador de Windows por compilacion cruzada, app Tauri, flujo de CI en `docs/ci`,
  token con `getrandom`, rutas sin prefijo extendido en Windows.
- Verificado: `fumi.exe` 17 de 17 en Wine (con un `bcryptprimitives.dll` de prueba, que Wine 8 no trae);
  app de escritorio con ventana real en Linux (Xvfb).
- Sin verificar: instalador y ventana en un Windows real; el flujo de CI no se ha ejecutado.
- Repositorio privado: github.com/jmovi093/fumi.
- Siguiente: probar en Windows, activar CI, y la lista "Despues del MVP".

## 2026-12-17 — M5 y M6 completos
- Hecho: interfaz web, recorrido e2e, peores casos, binario release en `~/bin/fumi`.
- Publicado: servicios de usuario `fumi` y `fumi-demo-api`; `tailscale serve` en el puerto 8445.
  Espacio de revision en `~/fumi-revision` (copias, no los originales).
- Verificado: `scripts/check.sh`, `scripts/e2e.mjs` 12 de 12, demo 17 de 17 por HTTPS.
- Siguiente: M7, CI y escritorio.

## 2026-12-17 — M2, M3 y M4 completos
- Hecho: `fumi-core` (coleccion, variables, herencia, HTTP, QuickJS), CLI (`run`, `ls`, `check`, `new`,
  `serve`, `demo`), servidor con API, token, control de Host y vigilancia de archivos.
- Verificado: 22 pruebas; la coleccion demo da el mismo resultado en `fumi` y en el CLI oficial `bru`
  (8 peticiones, 17 comprobaciones); `fumi check` limpio en S12-Products.
- Siguiente: M5, interfaz.

## 2026-12-17 — M1 completo
- Hecho: `fumi-lang` (bloques sin perdidas, diccionarios, modelo tipado, escritura minima).
- Verificado: 9 pruebas; `tests/compat` 8/8 contra el parser oficial, incluidas las 5 peticiones reales de S12-Products.
- Siguiente: M2, `fumi-core` y CLI.

## 2026-12-17 — Arranque
- Hecho: investigacion del formato y la semantica, toolchain, documentos base (M0).
- Siguiente: M1, `fumi-lang`.

## Aviso de version nueva
`fumi-core::update` consulta la ultima release publica de GitHub (jmovi093/fumi). Ruta `/api/update` (cache 6 h), banner `UpdateBanner` en la UI (una vez por version, descartable) y `fumi update` en el CLI. Solo avisa: el escritorio abre la pagina de la release. Las releases las publica `.github/workflows/release.yml` al subir una etiqueta `vX.Y.Z` (instalador Windows, .deb y binario Linux). Pendiente: auto-instalacion firmada con el plugin updater de Tauri.
