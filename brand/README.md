# Marca: Fumi

Fumi (文, "carta", "mensaje" en japonés). Una petición es una carta que sale y vuelve con respuesta.

## Idea
Una **F** de bloques con la esquina superior izquierda doblada, como una hoja de papel. Un solo gesto,
describible en una frase. Los cortes son rectos y a 45 grados; no hay degradados ni sombras.

## Reglas de construcción
- Cuadrícula de 64 unidades. La F mide 28 x 40, con trazo de 10 y la esquina doblada de 10 x 10.
- Una sola figura y un solo acento: la esquina doblada.
- Esquinas del icono con radio 15 de 64.
- Debe leerse a 16 px (solo la F; en ese tamaño la esquina se pierde y no importa) y en un solo color.

## Colores
| Uso | Color |
|---|---|
| Tinta | `#14171c` |
| Papel | `#f4f1ea` |
| Acento sobre oscuro | `#3fc39a` |
| Acento sobre claro | `#0f7a5f` |

## Archivos
- `fumi-icon.svg` (icono sobre tinta), `fumi-icon-light.svg` (sobre papel), `favicon.svg`
- `fumi-glyph.svg`: la F sola, `currentColor` + esquina de acento, para la barra de la interfaz
- `fumi-wordmark.svg` / `fumi-wordmark-dark.svg`: "Fumi" con las letras construidas con la misma cuadrícula
- `fumi-icon-{512,256,128,64,32,16}.png`
- `preview.png`

## No hacer
Cambiar el ángulo de la esquina, rellenarla del mismo color que la F, agregar sombras, usar otra tipografía en el
nombre, ni poner el icono sobre fondos de color que se acerquen al acento.
