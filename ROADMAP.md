# Roadmap

Estados: `[ ]` pendiente, `[x]` hecho y verificado.

## M0 — Investigacion y base
- [x] Entorno Rust (en /mnt/data)
- [x] Investigar formato `.bru` y semantica de ejecucion desde el codigo oficial
- [x] Estructura del repo y documentos de seguimiento

## M1 — `fumi-lang`: leer y escribir `.bru`
- [x] Parser de bloques sin perdidas
- [x] Modelo tipado: peticion, carpeta, coleccion, entorno
- [x] Escritor que solo reescribe lo que cambio
- [x] Pruebas de compatibilidad contra `@usebruno/lang`

## M2 — `fumi-core` + CLI
- [x] Cargar coleccion (bruno.json, carpetas, entornos, .env)
- [x] Variables con la precedencia de Bruno y variables dinamicas
- [x] Ejecutar HTTP: params, headers, cuerpos, auth heredada
- [x] `fumi ls`, `fumi run`, `fumi check`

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
- [x] CI en GitHub Actions (fmt, clippy, pruebas; instalador de Windows a mano)
- [x] App Tauri (verificada en Linux)
- [x] Instalador de Windows generado
- [x] Instalador probado en Windows 11 (VM) y paquete .deb probado en Linux

## M8 — Cierre del MVP
- [x] Ventana de escritorio sin marco, con barra propia
- [x] Generar codigo (11 lenguajes) en interfaz, CLI y MCP
- [x] Historial de respuestas con comparacion
- [x] Iteraciones con datos JSON (`datos/*.json`), editor de tabla
- [x] Servidor MCP por stdio (`fumi mcp`)

## Despues del MVP
- Auth: OAuth2, Digest, AWS SigV4, NTLM
- Importar Postman, OpenAPI, Insomnia, cURL
- Cookies, proxy, certificados de cliente
- GraphQL con esquema, WebSocket, gRPC
- Formato OpenCollection (YAML) de las versiones nuevas de Bruno
- TUI con `ratatui`
