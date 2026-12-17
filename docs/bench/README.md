# Firu frente a Bruno

Medido el 2026-12-17 en un i5-6500T con 16 GB, Debian 12, pantalla virtual (Xvfb, sin GPU) y con el
server en uso normal. Bruno 4.4.0 (escritorio y `bru`). Medianas. Caché de disco caliente.
Las colecciones son `.bru` idénticas, de una petición GET con una aserción y una prueba cada una,
contra una API local.

## Aplicación de escritorio

| | Firu | Bruno |
|---|---|---|
| Primer pintado | 0,37 s | 3,77 s |
| Lista para usar, 100 peticiones | 0,96 s | 4,13 s |
| Lista para usar, 1000 peticiones | 2,0 s | 4,13 s |
| Memoria en reposo, 100 peticiones | 293 MB | 518 MB |
| Memoria en reposo, 1000 peticiones | 539 MB | 518 MB |
| CPU en reposo | 0,5 % | 8,5 a 10,6 % |

"Lista" es el primer instante desde el que la pantalla ya no cambia. En Firu incluye la colección
cargada en el árbol; en Bruno la colección aparece sin abrir.

## Abrir cosas (clic hasta verlo)

| | Firu | Bruno |
|---|---|---|
| Abrir colección de 100 | 201 ms | 377 ms |
| Abrir colección de 1000 | 931 ms | 2321 ms |
| Abrir una petición (100) | 144 ms | 189 ms |
| Abrir una petición (1000) | 175 ms | 192 ms |
| Abrir otra petición (100) | 66 ms | 102 ms |
| Abrir otra petición (1000) | 145 ms | 138 ms |

Aquí Firu se midió en Chromium (la interfaz web), no en la ventana de escritorio, que usa WebKit en
Linux. En Bruno, abrir una carpeta es un paso aparte (unos 265 ms); Firu las muestra abiertas.

## Línea de comandos

| | Firu | `bru` |
|---|---|---|
| `--version` | 2,7 ms | 1604 ms |
| Ejecutar 10 peticiones | 40 ms | 3,14 s |
| Ejecutar 100 peticiones | 0,31 s | 14,7 s |
| Ejecutar 1000 peticiones | 2,8 s | 127 s |
| Memoria máxima, 1000 peticiones | 13 MB | 561 MB |

## Tamaño

| | Firu | Bruno |
|---|---|---|
| Instalador de Windows | 5,2 MB | 143 MB |
| Instalado en Linux | 13 MB la CLI, unos 17 MB la app | 552 MB |

Firu usa el motor web del sistema (WebView2 o WebKitGTK), que no está en esas cifras; Bruno trae el
suyo.

## Qué se corrigió gracias a medir

- Firu creaba un cliente HTTP por petición: 1000 peticiones pasaron de 8,6 s a 2,8 s al reutilizarlo.
- El árbol se redibujaba entero en cada cambio: abrir una petición con 1000 pasó de 735 ms a 175 ms.

## Límites de la comparación

Bruno hace mucho más que Firu, y parte de su costo viene de ahí. No se midió en Windows ni con caché
fría.

## Repetirlo

`gen.mjs` crea las colecciones; `desktop.py` mide arranque y memoria; `ui.mjs` mide los clics;
`profile.py` prepara un perfil de Bruno. Las rutas apuntan a `/mnt/data/dev/bench`. La línea de
comandos se midió con `hyperfine`.
