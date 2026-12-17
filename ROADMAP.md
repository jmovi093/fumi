# Roadmap

Estados: `[ ]` pendiente, `[x]` hecho y verificado.

## M0 — Investigacion y base
- [x] Entorno Rust (en /mnt/data)
- [x] Investigar formato `.bru` y semantica de ejecucion desde el codigo oficial
- [x] Estructura del repo y documentos de seguimiento

## M1 — `firu-lang`: leer y escribir `.bru`
- [x] Parser de bloques sin perdidas
- [x] Modelo tipado: peticion, carpeta, coleccion, entorno
- [x] Escritor que solo reescribe lo que cambio
- [x] Pruebas de compatibilidad contra `@usebruno/lang`

## M2 — `firu-core` + CLI
- [x] Cargar coleccion (bruno.json, carpetas, entornos, .env)
- [x] Variables con la precedencia de Bruno y variables dinamicas
- [x] Ejecutar HTTP: params, headers, cuerpos, auth heredada
- [x] `firu ls`, `firu run`, `firu check`

## M3 — Scripts y pruebas
- [x] QuickJS aislado con `req`, `res`, `bru`
- [x] `vars:post-response`, `assert`, `script:*`, `tests`
- [x] Reporte JSON y codigo de salida para CI

## M4 — Servidor local
- [x] API REST sobre el nucleo, con token
- [x] Vigilancia de archivos: cambios externos se reflejan en vivo

## M5 — Interfaz
- [x] Arbol de la coleccion, pestanas, editor de peticion
- [x] Visor de respuesta (JSON, headers, pruebas, tiempo, tamano)
- [x] Entornos y variables
- [x] Paleta de comandos y atajos
- [x] Crear, renombrar, borrar

## M6 — Revision
- [x] Coleccion demo con API de prueba integrada
- [x] Prueba de punta a punta en navegador, peores casos (`break-ui`)
- [x] Publicado por Tailscale para que Josue lo revise

## M7 — Escritorio y CI
- [ ] CI en GitHub Actions: flujo escrito en `docs/ci`, falta activarlo (permiso `workflow`) y verlo pasar
- [x] App Tauri (verificada en Linux)
- [x] Instalador de Windows generado
- [x] Instalador probado en Windows 11 (VM) y paquete .deb probado en Linux

## Despues del MVP
- Runner de carpeta con vista de resultados en la UI, iteraciones con CSV/JSON
- Auth: OAuth2, Digest, AWS SigV4, NTLM
- Importar Postman, OpenAPI, Insomnia, cURL
- Generar codigo (curl, fetch, reqwest)
- Cookies, proxy, certificados de cliente
- Historial de respuestas y comparacion
- GraphQL con esquema, WebSocket, gRPC
- Formato OpenCollection (YAML) de las versiones nuevas de Bruno
- Servidor MCP para que un agente maneje Firu directamente
- TUI con `ratatui`
