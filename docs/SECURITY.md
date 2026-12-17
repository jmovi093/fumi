# Seguridad

El servidor puede leer y escribir archivos de la coleccion y hacer peticiones a cualquier red
que vea la maquina. Quien tenga el token controla eso.

- Escucha en `127.0.0.1` por defecto. Para red hay que pedirlo (`--host`), idealmente la IP de Tailscale.
- Toda ruta `/api` exige token.
- Se valida el header `Host` (evita DNS rebinding) y no hay CORS abierto.
- Las rutas de archivo se confinan a la carpeta abierta (se rechazan `..` y enlaces que salgan).
- Scripts en QuickJS sin APIs del sistema, con limites de memoria y tiempo.
- Secretos: `.env` (ignorado por git), nunca escritos en `.bru`.
