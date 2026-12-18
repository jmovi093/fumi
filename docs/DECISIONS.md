# Decisiones

## 001 — Compatible con `.bru`, con marca propia
Josue ya usa colecciones `.bru`; compatibilidad le da valor desde el dia uno. Nombre y diseno propios.

## 002 — UI web en vez de egui/iced
Las skills de diseno son de web; el servidor se revisa desde cualquier dispositivo por Tailscale;
Tauri la convierte en app de escritorio. La logica sigue en Rust.

## 003 — Parser propio por bloques, sin nom/pest
El formato se separa por lineas. A mano es corto, legible para aprender y permite conservar
el texto original (sin perdidas), que un AST generado complica.

## 004 — QuickJS (rquickjs) para scripts
Es el motor del modo seguro de Bruno. Sin acceso a disco ni red, con limite de memoria y tiempo.
`require` de librerias npm queda fuera.

## 005 — Toolchain en /mnt/data
`/home` de jmvserver estaba al 98%.

## 006 — Escritorio como envoltorio fino
La app Tauri no usa IPC: carga la misma interfaz desde el servidor local. Un solo camino de código
para web y escritorio, y la ventana no recibe permisos nativos. Vive fuera del workspace para no
cargar sus dependencias en las compilaciones normales.

## 007 — Instalador de Windows por compilación cruzada
Destino `x86_64-pc-windows-gnu` desde Linux, sin las herramientas de Microsoft. Tauri lo considera
experimental; el flujo de CI construye la versión MSVC en Windows.

## 008 — Ventana sin marco con barra propia
Bruno dibuja su barra; el marco gris de GTK y el menu nativo se veian ajenos. La ventana usa
`decorations(false)` y la interfaz dibuja minimizar, maximizar y cerrar. Esto corrige la decision 006:
la ventana si recibe cuatro permisos (minimizar, maximizar, cerrar, arrastrar) y una orden propia
(`open_folder`), y solo para `http://127.0.0.1:*` (`desktop/capabilities/default.json`). Sin menu nativo,
Abrir carpeta pasa a ser boton y Ctrl+O.

## 009 — Datos de iteraciones en JSON, no CSV
Un archivo `datos/<nombre>.json` con una lista de objetos; cada objeto es una iteracion y sus claves
son variables (`{{usuario}}`) mas `{{iteracion}}`. Razones: conserva tipos (numeros, booleanos), no
hay problemas de comas ni comillas, un agente lo genera sin esfuerzo, y la interfaz lo edita como tabla.
Los valores de la tabla se guardan como numero o booleano si lo parecen. `datos/` no aparece en el arbol de peticiones.

## 010 — Historial de respuestas fuera de la coleccion
Las ultimas 20 respuestas por peticion viven en `~/.config/firu/history/`, con permisos 600, no en la
carpeta de la coleccion: no ensucian git ni se comparten por Syncthing. Los headers `authorization`,
`cookie`, `x-api-key` y `proxy-authorization` de la peticion se guardan como `***`. Cuerpos de mas de
512 KB se recortan; los binarios no se guardan.

## 011 — Generar codigo desde la peticion ya preparada
`firu_core::prepare_only` arma la peticion con herencia, variables y auth (sin enviarla ni correr
scripts) y `codegen` la traduce: cURL, PowerShell, HTTPie, fetch, axios, Python, Rust, Go, PHP, C# y Java.
Un solo lugar para CLI, interfaz y MCP. Limite: los scripts `pre-request` no se ejecutan, asi que lo que
cambien en la peticion no aparece.

## 012 — MCP por stdio dentro del mismo binario
`firu mcp <carpeta>` habla JSON-RPC por lineas (protocolo 2025-06-18) sobre stdin/stdout. Sin dependencias nuevas
ni servicio de red: el agente lo lanza como proceso hijo. Se limita a la carpeta indicada (rutas con `..`
se rechazan). Herramientas en `docs/MCP.md`.
