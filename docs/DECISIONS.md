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
experimental; el flujo de CI en `docs/ci` construye la versión MSVC en Windows.
