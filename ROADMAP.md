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
- [ ] Cargar coleccion (bruno.json, carpetas, entornos, .env)
- [ ] Variables con la precedencia de Bruno y variables dinamicas
- [ ] Ejecutar HTTP: params, headers, cuerpos, auth heredada
- [ ] `firu ls`, `firu run`, `firu check`

## M3 — Scripts y pruebas
- [ ] QuickJS aislado con `req`, `res`, `bru`
- [ ] `vars:post-response`, `assert`, `script:*`, `tests`
- [ ] Reporte JSON y codigo de salida para CI

## M4 — Servidor local
- [ ] API REST sobre el nucleo, con token
- [ ] Vigilancia de archivos: cambios externos se reflejan en vivo

## M5 — Interfaz
- [ ] Arbol de la coleccion, pestanas, editor de peticion
- [ ] Visor de respuesta (JSON, headers, pruebas, tiempo, tamano)
- [ ] Entornos y variables
- [ ] Paleta de comandos y atajos
- [ ] Crear, renombrar, borrar

## M6 — Revision
- [ ] Coleccion demo con API de prueba integrada
- [ ] Prueba de punta a punta en navegador, peores casos (`break-ui`)
- [ ] Publicado por Tailscale para que Josue lo revise

## M7 — Escritorio y CI
- [ ] CI en GitHub Actions (fmt, clippy, pruebas)
- [ ] App Tauri e instalador de Windows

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
